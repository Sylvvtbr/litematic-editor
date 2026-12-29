"""Gera o atlas de texturas 16x16 do Minecraft (26.4.1) para o visualizador 3D.

Fonte: https://github.com/misode/mcmeta (branch `assets`), contendo texturas,
blockstates e models oficiais da versao atual do Minecraft Java.

Saida:
  assets/block_atlas.png     atlas 1024x1024 com tiles 16x16 (NEAREST, sem padding)
  assets/block_textures.json mapeamento bloco -> 6 tiles [up, down, north, south, east, west]

Uso: python tools/build_atlas.py
Os downloads brutos ficam em tools/cache/mcmeta-assets.zip.
"""

from __future__ import annotations

import io
import json
import urllib.request
import zipfile
from pathlib import Path

from PIL import Image

ROOT = Path(__file__).resolve().parent.parent
CACHE = ROOT / "tools" / "cache"
ASSETS = ROOT / "assets"
CACHE.mkdir(parents=True, exist_ok=True)

ZIP_URL = "https://codeload.github.com/misode/mcmeta/zip/refs/heads/assets"
ZIP_PATH = CACHE / "mcmeta-assets.zip"
PREFIX = "mcmeta-assets/assets/minecraft/"

TILE = 16
ATLAS_W = 1024
ATLAS_H = 1024
TILES_PER_ROW = ATLAS_W // TILE

FACES = ["up", "down", "north", "south", "east", "west"]


def fetch_zip() -> Path:
    if ZIP_PATH.exists() and ZIP_PATH.stat().st_size > 1_000_000:
        print(f"[cache] {ZIP_PATH.name}")
        return ZIP_PATH
    print(f"[download] {ZIP_URL}")
    req = urllib.request.Request(ZIP_URL, headers={"User-Agent": "litematic-editor-atlas-builder/1.0"})
    data = urllib.request.urlopen(req, timeout=300).read()
    ZIP_PATH.write_bytes(data)
    print(f"         {len(data)} bytes")
    return ZIP_PATH


def norm_tex(ref: str) -> str | None:
    if not isinstance(ref, str) or not ref or ref.startswith("#"):
        return None
    ref = ref.removeprefix("minecraft:")
    if ref.startswith("block/"):
        return ref
    return "block/" + ref


def resolve_textures(
    block_name: str,
    blockstates: dict,
    models: dict,
) -> dict[str, str]:
    """Resolve as referencias de textura para as 6 faces de um bloco."""
    bs = blockstates.get(block_name)
    model_id = None
    if isinstance(bs, dict):
        variants = bs.get("variants")
        if isinstance(variants, dict):
            variant = variants.get("") or next(iter(variants.values()), None)
            if isinstance(variant, dict):
                model_id = variant.get("model")
            elif isinstance(variant, list) and variant:
                model_id = variant[0].get("model")
        if model_id is None and isinstance(bs.get("multipart"), list):
            for part in bs["multipart"]:
                apply = part.get("apply")
                if isinstance(apply, dict):
                    model_id = apply.get("model")
                    break
                if isinstance(apply, list) and apply:
                    model_id = apply[0].get("model")
                    break
    if model_id is None:
        model_id = f"minecraft:block/{block_name}"

    model_key = model_id.removeprefix("minecraft:")
    if model_key.startswith("block/"):
        model_key = model_key.removeprefix("block/")

    # Mescla texturas do modelo e de seus parents
    merged: dict[str, str] = {}
    seen: set[str] = set()
    cur = model_key
    while cur and cur not in seen:
        seen.add(cur)
        model = models.get(cur)
        if not isinstance(model, dict):
            break
        for k, v in (model.get("textures") or {}).items():
            if isinstance(v, str):
                merged.setdefault(k, v)
        parent = model.get("parent")
        if isinstance(parent, str):
            parent = parent.removeprefix("minecraft:")
            cur = parent.removeprefix("block/") if parent.startswith("block/") else parent
        else:
            break

    # Resolve aliases como "#side" / "#all"
    def resolve(ref: str | None, depth: int = 0) -> str | None:
        if not ref or depth > 6:
            return None
        if ref.startswith("#"):
            return resolve(merged.get(ref[1:]), depth + 1)
        return norm_tex(ref)

    out: dict[str, str] = {}
    for face in FACES:
        ref = resolve(merged.get(face))
        if not ref:
            ref = resolve(merged.get("front" if face == "north" else "side"))
        if not ref:
            ref = resolve(merged.get("all"))
        if not ref:
            ref = resolve(merged.get("particle"))
        if not ref:
            ref = resolve(merged.get("texture"))
        if not ref:
            ref = norm_tex(block_name)
        if ref:
            out[face] = ref
    return out


def main() -> None:
    zf = zipfile.ZipFile(fetch_zip())
    names = zf.namelist()

    textures: dict[str, bytes] = {}
    blockstates: dict[str, dict] = {}
    models: dict[str, dict] = {}
    for name in names:
        if not name.startswith(PREFIX):
            continue
        rel = name[len(PREFIX):]
        if rel.startswith("textures/block/") and rel.endswith(".png"):
            textures[rel[len("textures/"):-4]] = zf.read(name)
        elif rel.startswith("blockstates/") and rel.endswith(".json"):
            try:
                blockstates[rel[len("blockstates/"):-5]] = json.loads(zf.read(name))
            except Exception:
                pass
        elif rel.startswith("models/block/") and rel.endswith(".json"):
            try:
                models[rel[len("models/block/"):-5]] = json.loads(zf.read(name))
            except Exception:
                pass

    print(f"Texturas: {len(textures)}, blockstates: {len(blockstates)}, models: {len(models)}")

    catalog = json.loads((ASSETS / "blocks.json").read_text(encoding="utf-8"))
    blocks: dict[str, list[int | None]] = {}
    needed: set[str] = set()

    for b in catalog:
        bid = b["id"]
        short = bid.removeprefix("minecraft:")
        resolved = resolve_textures(short, blockstates, models)
        face_refs: list[str | None] = []
        for face in FACES:
            ref = resolved.get(face)
            if ref not in textures:
                # tentativas de fallback por nome de bloco
                for candidate in (
                    short,
                    f"{short}_side",
                    f"{short}_top",
                    f"{short}_bottom",
                    f"{short}_pane_top",
                    "glass_pane_top" if short.endswith("glass_pane") else "",
                ):
                    if not candidate:
                        continue
                    if candidate in textures:
                        ref = candidate
                        break
            face_refs.append(ref if ref in textures else None)
        blocks[bid] = face_refs
        needed.update(r for r in face_refs if r)

    texture_list: list[str] = sorted(needed)
    tex_index = {t: i for i, t in enumerate(texture_list)}
    if len(texture_list) > TILES_PER_ROW * ATLAS_H // TILE:
        raise RuntimeError(f"Atlas cheio: {len(texture_list)} texturas")

    atlas = Image.new("RGBA", (ATLAS_W, ATLAS_H), (255, 0, 255, 255))
    for i, tex_name in enumerate(texture_list):
        im = Image.open(io.BytesIO(textures[tex_name])).convert("RGBA")
        if im.size != (TILE, TILE):
            im = im.resize((TILE, TILE), Image.Resampling.NEAREST)
        x = (i % TILES_PER_ROW) * TILE
        y = (i // TILES_PER_ROW) * TILE
        atlas.paste(im, (x, y))

    atlas.save(ASSETS / "block_atlas.png", optimize=True)

    fallback = tex_index.get("block/stone", 0)
    out = {
        "tile": TILE,
        "atlas": [ATLAS_W, ATLAS_H],
        "tiles_per_row": TILES_PER_ROW,
        "textures": texture_list,
        "blocks": {
            bid: [tex_index.get(r, fallback) if r else fallback for r in refs]
            for bid, refs in blocks.items()
        },
    }
    (ASSETS / "block_textures.json").write_text(
        json.dumps(out, ensure_ascii=False, separators=(",", ":")), encoding="utf-8"
    )
    missing = sum(1 for refs in blocks.values() if all(r is None for r in refs))
    print(f"Atlas: {len(texture_list)} texturas, {len(blocks)} blocos, {missing} sem textura")
    print(f"block_atlas.png: {(ASSETS / 'block_atlas.png').stat().st_size} bytes")
    print(f"block_textures.json: {(ASSETS / 'block_textures.json').stat().st_size} bytes")


if __name__ == "__main__":
    main()
