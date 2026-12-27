"""Gera os dados embutidos do editor: catalogo de blocos (EN/PT-BR/propriedades)
e pacote de icones 48x48 a partir de fontes publicas de Minecraft.

Fontes:
  - https://craftingcodex.com/tools/items/block-ids  (lista integral Java 26.4.1, EN, icones)
  - https://raw.githubusercontent.com/misode/mcmeta/assets/assets/minecraft/lang/pt_br.json
  - https://raw.githubusercontent.com/PrismarineJS/minecraft-data/master/data/pc/26.1/blocks.json
  - https://github.com/Owen1212055/mc-assets  (renders 256x256 dos itens)

Uso: python tools/build_catalog.py
Os downloads brutos ficam em tools/cache/ para permitir regenerar sem rede.
"""

from __future__ import annotations

import io
import json
import re
import struct
import urllib.request
import zipfile
from pathlib import Path

from PIL import Image

ROOT = Path(__file__).resolve().parent.parent
CACHE = ROOT / "tools" / "cache"
ASSETS = ROOT / "assets"
CACHE.mkdir(parents=True, exist_ok=True)
ASSETS.mkdir(parents=True, exist_ok=True)

SOURCES = {
    "block_ids.html": "https://craftingcodex.com/tools/items/block-ids",
    "pt_br.json": "https://raw.githubusercontent.com/misode/mcmeta/assets/assets/minecraft/lang/pt_br.json",
    "blocks.json": "https://raw.githubusercontent.com/PrismarineJS/minecraft-data/master/data/pc/26.1/blocks.json",
    "mc-assets.zip": "https://codeload.github.com/Owen1212055/mc-assets/zip/refs/heads/main",
}
CODEDEX_ICON_BASE = "https://craftingcodex.com"


def fetch(name: str) -> Path:
    dest = CACHE / name
    if dest.exists() and dest.stat().st_size > 0:
        print(f"[cache] {name}")
        return dest
    url = SOURCES[name]
    print(f"[download] {url}")
    req = urllib.request.Request(url, headers={"User-Agent": "litematic-editor-catalog-builder/1.0"})
    data = urllib.request.urlopen(req, timeout=180).read()
    dest.write_bytes(data)
    print(f"         {len(data)} bytes")
    return dest


def parse_codedex(html: str) -> list[dict]:
    pattern = re.compile(
        r'<tr data-id="(minecraft:[a-z0-9_]+)">\s*'
        r'<th scope="row" class="bn"><img[^>]*src="([^"]+)"[^>]*>(.*?)</th>',
        re.S,
    )
    out = []
    seen = set()
    for match in pattern.finditer(html):
        block_id, icon_path, raw_name = match.groups()
        if block_id in seen:
            continue
        seen.add(block_id)
        name = re.sub(r"<[^>]+>", "", raw_name).strip()
        out.append({"id": block_id, "en": name, "icon_url": CODEDEX_ICON_BASE + icon_path})
    return out


def main() -> None:
    html = fetch("block_ids.html").read_text(encoding="utf-8")
    blocks = parse_codedex(html)
    print(f"Blocos no catalogo: {len(blocks)}")
    assert len(blocks) > 1200, "falha ao extrair catalogo"

    pt_lang = json.loads(fetch("pt_br.json").read_text(encoding="utf-8"))
    mc_data = json.loads(fetch("blocks.json").read_text(encoding="utf-8"))
    # Propriedades permitidas por bloco; o primeiro valor de cada lista e o padrao
    # escolhido ao preencher propriedades ausentes numa substituicao.
    state_props: dict[str, dict[str, list[str]]] = {}
    for entry in mc_data:
        props: dict[str, list[str]] = {}
        for prop in entry.get("states") or []:
            vals = prop.get("values")
            if vals is None:
                vals = ["false", "true"] if prop.get("type") == "bool" else [str(i) for i in range(prop.get("num_values", 1))]
            props[prop["name"]] = vals
        state_props["minecraft:" + entry["name"]] = props

    pt_keys = {k.removeprefix("block.minecraft."): v for k, v in pt_lang.items() if k.startswith("block.minecraft.")}

    mc_assets = fetch("mc-assets.zip")
    asset_map: dict[str, bytes] = {}
    with zipfile.ZipFile(mc_assets) as zf:
        for info in zf.infolist():
            if "/item-assets/" in info.filename and info.filename.endswith(".png"):
                asset_map[Path(info.filename).stem.upper()] = zf.read(info)

    icon_cache = CACHE / "codex_icons"
    icon_cache.mkdir(exist_ok=True)

    catalog = []
    packed = bytearray(b"LITPACK1" + struct.pack("<I", 0))
    count = 0
    from_mc_assets = 0
    from_codex = 0

    for b in blocks:
        bid = b["id"]
        short = bid.removeprefix("minecraft:")
        display_pt = pt_keys.get(short, b["en"])
        catalog.append({
            "id": bid,
            "en": b["en"],
            "pt": display_pt,
            "p": state_props.get(bid, {}),
        })

        # 1) Render 256x256 do mc-assets (preferencial)
        png_bytes = asset_map.get(short.upper())
        source = "mc-assets"
        if png_bytes is not None:
            from_mc_assets += 1
        else:
            # 2) Icone 24x24 do Crafting Codex (cobre blocos sem forma de item)
            icon_file = icon_cache / (short + ".png")
            if icon_file.exists():
                png_bytes = icon_file.read_bytes()
            else:
                try:
                    req = urllib.request.Request(b["icon_url"], headers={"User-Agent": "litematic-editor-catalog-builder/1.0"})
                    png_bytes = urllib.request.urlopen(req, timeout=20).read()
                    icon_file.write_bytes(png_bytes)
                except Exception as exc:  # noqa: BLE001
                    print(f"  [aviso] icone indisponivel para {bid}: {exc}")
                    png_bytes = None
            source = "codex"
            if png_bytes is not None:
                from_codex += 1

        if png_bytes:
            try:
                im = Image.open(io.BytesIO(png_bytes)).convert("RGBA")
                if source == "codex" and im.size != (24, 24):
                    pass
                im = im.resize((48, 48), Image.Resampling.LANCZOS if source == "mc-assets" else Image.Resampling.NEAREST)
                buf = io.BytesIO()
                im.save(buf, format="PNG", optimize=True)
                png_bytes = buf.getvalue()
            except Exception as exc:  # noqa: BLE001
                print(f"  [aviso] falha ao processar icone {bid}: {exc}")
                png_bytes = None

        if png_bytes:
            name_bytes = bid.encode("utf-8")
            packed.extend(struct.pack("<I", len(name_bytes)))
            packed.extend(name_bytes)
            packed.extend(struct.pack("<I", len(png_bytes)))
            packed.extend(png_bytes)
            count += 1

    struct.pack_into("<I", packed, 8, count)
    (ASSETS / "blocks.json").write_text(json.dumps(catalog, ensure_ascii=False, separators=(",", ":")), encoding="utf-8")
    (ASSETS / "icons.bin").write_bytes(packed)

    # Icone da janela (256x256) e .ico para o executavel Windows
    src_icon = ROOT / "icone.png"
    if src_icon.exists():
        im = Image.open(src_icon).convert("RGBA")
        im256 = im.resize((256, 256), Image.Resampling.LANCZOS)
        im256.save(ASSETS / "window_icon.png", optimize=True)
        im256.save(ASSETS / "window_icon.ico", format="ICO", sizes=[(16, 16), (32, 32), (48, 48), (64, 64), (128, 128), (256, 256)])

    print(f"Icons: {count} ({from_mc_assets} mc-assets, {from_codex} codex)")
    print(f"blocks.json: {(ASSETS / 'blocks.json').stat().st_size} bytes")
    print(f"icons.bin:   {(ASSETS / 'icons.bin').stat().st_size} bytes")


if __name__ == "__main__":
    main()
