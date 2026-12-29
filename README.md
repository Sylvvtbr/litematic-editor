# <img src="icone.png" width="52" alt="Litematic Editor icon"> Litematic / Schematic Editor

[Português (BR)](README.pt-BR.md)

A desktop application written in **Rust** for swapping materials inside
`.litematic` files (Minecraft Java Edition, Litematica mod format) while keeping
the rest of the schematic intact.

## Editions

| Executable | Description |
| --- | --- |
| `litematic-editor.exe` | **Main edition** — includes the real-time 3D schematic viewer with official Minecraft textures |
| `litematic-editor-lite.exe` | **Lite edition** — the compact, lightweight version without the 3D viewer (~11 MB) |

Both share the same material editor, item checklist and auto-saved progress.

## Compatibility

Currently compatible with the current version of **Minecraft Java Edition 26.4.1**
(full catalog of 1,311 blocks, with English and Brazilian Portuguese names).
Schematics from other versions remain readable as long as their block IDs exist
in the catalog; blocks from older versions or mods are left untouched unless you
choose to replace them.

## How to use

There are two tabs at the top: **Material List** (schematic editor) and
**Item Checklist** (collection calculator).

### Material List tab

1. Run `target/release/litematic-editor.exe` (or `cargo run --release`).
2. Click the folder button (or drag a `.litematic` file onto the window, or pass
   its path as a command-line argument) to load a schematic.
3. Two **scroll-synchronized** lists appear in the middle of the window:
   - **Originals:** blocks used in the schematic (grouped by base block ID,
     ignoring block states/properties; air is omitted).
   - **Your Choices:** click any row to open the block picker.
4. In the picker, type a block name in English, Portuguese or its technical ID
   (e.g. `stone bricks`, `tijolos`, `deepslate`) and pick the replacement.
   Use `↑`/`↓` + `Enter`, or click. "Restore original" reverts that row.
5. Tick **Export material list as .Json** next to **Save As...** to also write a
   Litematica-compatible material list `.json` alongside the saved `.litematic`
   (using the current replacements and Litematica's item-counting rules for
   doors, double slabs, candles, snow, etc.).
6. Click **Save As...** to open the standard Windows save dialog and choose the
   name and location of the new `.litematic`. The original file is not modified.

### Item Checklist tab

1. Click the folder button next to **Material JSONs** to add one or more
   `.json` material lists exported by Litematica (you can also drag them onto
   the window or pass them as command-line arguments).
2. For each loaded JSON, set **Times Built** to multiply all of its item counts
   (e.g. `3` to collect materials for three copies).
3. All materials are merged and sorted into a checklist with checkboxes, icons
   and total quantities. Check off items as you collect them; **Clear checks**
   resets the marks.
4. Hover the mouse over an item to see an overlay breaking the quantity down into
   Shulker Boxes (27 stacks of 64), Stacks (64) and loose items — for example:
   `4 Shulkerbox + 1 Stack + 1 item = 6977`.
5. Progress is **saved automatically** to
   `%APPDATA%/LitematicEditor/checklist_state.json` (all loaded material lists,
   their build multipliers and checked items), and restored on the next launch.
   You can also use **Export checklist...** to write a portable progress file and
   import it later through the same **Material JSONs** folder button (or drag & drop).

### 3D Viewer (main edition)

A small 3D preview sits on the **right side of the Material List tab**, rendered
with the official Minecraft 16×16 block textures and a grid floor. Every material
replacement you make is reflected **in real time**, without reloading the schematic.

- **Left mouse drag:** orbit the model
- **Mouse scroll:** zoom in / out
- **Right / middle mouse drag:** pan
- **Buttons next to the viewport:** reset camera, isometric / top / front / side
  presets, zoom +/−, grid toggle, orthographic ↔ perspective, transparent blocks
  toggle, layer slice, plus a layer slider below the viewport.

### Language

English and Brazilian Portuguese, automatically detected from the Windows UI
language (`GetUserDefaultUILanguage`). A selector in the top-right corner lets
you switch manually or return to *Auto*. You can also force it with
`LITEMATIC_LANG=pt-BR` / `en` or `--pt-br` / `--en`.

## Roadmap

- [x] 3D schematic previewer (official block textures, grid floor, orbit/zoom)
- [x] Real-time material changes reflected in the previewer
- [x] Item collection planner generator (checklist with multipliers and pack breakdown)
- [ ] Mod support (if possible)
- [ ] Future in-game integration with mods

## What is preserved / adjusted when saving

- `BlockStates` (positions and palette indices), `Position`, `Size`,
  `Metadata`, `Entities`, `PendingBlockTicks`, `PendingFluidTicks` and all other
  NBT tags are preserved.
- Each `BlockStatePalette` entry with a replaced ID gets the new `Name`.
  Its `Properties` are filtered to keep only values valid for the new block,
  and required missing properties are filled with valid defaults.
- `TileEntities` whose `id` was replaced have their `id` updated when the new
  block supports a block entity; otherwise the obsolete tile entity is removed.
- `TotalBlocks` and `TimeModified` in `Metadata` are updated.
- Supports `.litematic` files stored as gzipped NBT (default), raw NBT, or a ZIP
  containing `schematic.nbt`.

## Embedded data

The executable is a single file and works offline:

- `assets/blocks.json`: full catalog of **1,311 blocks** from Minecraft Java
  26.4.1 with English names, official PT-BR names and allowed properties.
- `assets/icons.bin`: **1,311 packed 48×48 PNG icons**, generated from
  [Owen1212055/mc-assets](https://github.com/Owen1212055/mc-assets) (item renders,
  1,154 blocks) and the Crafting Codex catalog for the 157 blocks with no item form.
- `assets/window_icon.png` / `window_icon.ico`: resized version of the project
  icon, embedded in the window and in the Windows executable.

To regenerate the data (requires Python 3 + Pillow and internet access on the
first run):

```powershell
python tools\build_catalog.py
```

Raw downloads are cached in `tools\cache\`.

## Credits & authorship

- The icon (`icone.png`) is **based on the original Litematica mod icon**, but
  was **hand-drawn by me**.
- The code of this project was developed **with the assistance of artificial
  intelligence**.
- Catalog and translations: [misode/mcmeta](https://github.com/misode/mcmeta),
  [PrismarineJS/minecraft-data](https://github.com/PrismarineJS/minecraft-data),
  [Crafting Codex](https://craftingcodex.com/tools/items/block-ids) and
  [Owen1212055/mc-assets](https://github.com/Owen1212055/mc-assets).

## Building

Requires a stable Rust toolchain and, on Windows, MSVC Build Tools for `winres`.
The project is a Cargo workspace with a shared `core` crate plus the two editions.
Build each edition in its own command so Cargo does not unify the `wgpu` feature
into the lite build:

```powershell
cargo test --workspace
cargo build --release -p litematic-editor        # main (3D), ~18 MB
cargo build --release -p litematic-editor-lite   # lite, ~11 MB
```

## License

Distributed under the **MIT License**. See [LICENSE](LICENSE) for details.

## Project files

| File | Purpose |
| --- | --- |
| `crates/core/src/` | Shared UI (egui/eframe), NBT read/write, catalog, i18n, material lists, checklist |
| `crates/viewer3d/src/` | wgpu 3D renderer, camera, texture atlas and viewport controls |
| `crates/full/src/main.rs` | Main edition binary (`litematic-editor.exe`) |
| `crates/lite/src/main.rs` | Lite edition binary (`litematic-editor-lite.exe`) |
| `tools/build_catalog.py` | Generates `assets/blocks.json`, `assets/icons.bin` and the window icon |
| `tools/build_atlas.py` | Generates `assets/block_atlas.png` and `assets/block_textures.json` from official Minecraft assets |
