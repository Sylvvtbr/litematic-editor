use std::collections::{HashMap, HashSet};
use std::io::{Cursor, Read, Write};
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

use fastnbt::{SerOpts, Value};
use flate2::read::GzDecoder;
use flate2::write::GzEncoder;
use flate2::Compression;
use zip::write::SimpleFileOptions;

use crate::catalog::{is_air, is_block_entity_block, Catalog};

pub type Compound = HashMap<String, Value>;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Container {
    Gzip,
    Zip,
    Raw,
}

pub struct Schematic {
    pub path: PathBuf,
    pub display_name: String,
    pub root: Compound,
    pub container: Container,
    /// IDs base (sem propriedades) presentes na schematic, sem ar.
    pub materials: Vec<String>,
    /// Substituicoes definidas pelo usuario: ID original -> ID novo.
    pub replacements: HashMap<String, String>,
}

impl Schematic {
    pub fn load(path: &Path) -> Result<Self, String> {
        let bytes = std::fs::read(path).map_err(|e| format!("{}: {e}", path.display()))?;
        let (nbt_bytes, container) = extract_nbt(&bytes)?;
        let root: Compound = fastnbt::from_bytes(&nbt_bytes).map_err(|e| format!("NBT inválido: {e}"))?;

        if !root.contains_key("Regions") {
            return Err("Arquivo NBT não contém 'Regions' (não é uma .litematic?)".into());
        }

        let materials = collect_materials(&root);
        let display_name = match root.get("Metadata").and_then(as_compound).and_then(|m| m.get("Name")).and_then(as_str) {
            Some(name) if !name.is_empty() => name.to_string(),
            _ => path
                .file_stem()
                .map(|s| s.to_string_lossy().into_owned())
                .unwrap_or_else(|| "Schematic".into()),
        };

        Ok(Self {
            path: path.to_path_buf(),
            display_name,
            root,
            container,
            materials,
            replacements: HashMap::new(),
        })
    }

    pub fn set_replacement(&mut self, original: &str, new_block: Option<&str>) {
        match new_block {
            Some(new_id) if new_id != original => {
                self.replacements.insert(original.to_string(), new_id.to_string());
            }
            _ => {
                self.replacements.remove(original);
            }
        }
    }

    pub fn replacement_for(&self, original: &str) -> String {
        self.replacements
            .get(original)
            .cloned()
            .unwrap_or_else(|| original.to_string())
    }

    pub fn replacement_count(&self) -> usize {
        self.replacements.len()
    }

    /// Gera o NBT modificado e grava no formato original (gzip, zip ou cru).
    pub fn write_to(&self, dest: &Path, catalog: &Catalog) -> Result<(), String> {
        let mut root = self.root.clone();
        let mut total_blocks_update: Option<i32> = None;

        if let Some(Value::Compound(regions)) = root.get_mut("Regions") {
            for (_, region_val) in regions.iter_mut() {
                let Some(region) = as_compound_mut(region_val) else { continue };

                // 1) Substitui os nomes na paleta e ajusta as propriedades para o bloco novo
                if let Some(Value::List(palette)) = region.get_mut("BlockStatePalette") {
                    for entry in palette.iter_mut() {
                        let Some(entry_map) = as_compound_mut(entry) else { continue };
                        let Some(old_name) = entry_map.get("Name").and_then(as_str).map(str::to_string) else { continue };
                        let Some(new_name) = self.replacements.get(&old_name) else { continue };

                        entry_map.insert("Name".into(), Value::String(new_name.clone()));
                        let current_props = entry_map.get("Properties").and_then(as_compound).map(|m| {
                            m.iter()
                                .filter_map(|(k, v)| as_str(v).map(|s| (k.clone(), s.to_string())))
                                .collect::<HashMap<_, _>>()
                        });
                        let adjusted = catalog
                            .get(new_name)
                            .map(|def| def.adjust_properties(current_props.as_ref()))
                            .unwrap_or(None);
                        match adjusted {
                            Some(props) if !props.is_empty() => {
                                let map: Compound = props.into_iter().map(|(k, v)| (k, Value::String(v))).collect();
                                entry_map.insert("Properties".into(), Value::Compound(map));
                            }
                            _ => {
                                entry_map.remove("Properties");
                            }
                        }
                    }
                }

                // 2) Mantem TileEntities coerentes com a paleta substituida
                if let Some(Value::List(tile_entities)) = region.get_mut("TileEntities") {
                    let mut kept = Vec::with_capacity(tile_entities.len());
                    for te in tile_entities.iter() {
                        let replacement = as_compound(te)
                            .and_then(|m| m.get("id"))
                            .and_then(as_str)
                            .and_then(|old_id| self.replacements.get(old_id));
                        match replacement {
                            Some(new_id) if is_block_entity_block(new_id) => {
                                let mut updated = te.clone();
                                if let Some(map) = as_compound_mut(&mut updated) {
                                    map.insert("id".into(), Value::String(new_id.clone()));
                                }
                                kept.push(updated);
                            }
                            Some(_) => {} // o bloco novo nao tem tile entity
                            None => kept.push(te.clone()),
                        }
                    }
                    *tile_entities = kept;
                }

                // 3) Recalcula TotalBlocks caso alguma substituicao envolva ar
                if self.replacements.values().any(|v| is_air(v)) {
                    if let Some(total) = count_non_air_blocks(region) {
                        total_blocks_update = Some(total);
                    }
                }
            }
        }
        if let Some(total) = total_blocks_update {
            root.insert("TotalBlocks".into(), Value::Int(total));
        }

        let now = SystemTime::now().duration_since(UNIX_EPOCH).unwrap_or_default().as_millis() as i64;
        if let Some(meta) = root.get_mut("Metadata").and_then(as_compound_mut) {
            meta.insert("TimeModified".into(), Value::Long(now));
        }

        let nbt_bytes = fastnbt::to_bytes_with_opts(&root, SerOpts::new().root_name("Schematic"))
            .map_err(|e| format!("erro ao serializar NBT: {e}"))?;

        let out = match self.container {
            Container::Gzip => {
                let mut enc = GzEncoder::new(Vec::new(), Compression::default());
                enc.write_all(&nbt_bytes).map_err(|e| e.to_string())?;
                enc.finish().map_err(|e| e.to_string())?
            }
            Container::Raw => nbt_bytes,
            Container::Zip => {
                let mut enc = GzEncoder::new(Vec::new(), Compression::default());
                enc.write_all(&nbt_bytes).map_err(|e| e.to_string())?;
                let nbt_gz = enc.finish().map_err(|e| e.to_string())?;
                let mut zip = zip::ZipWriter::new(Cursor::new(Vec::new()));
                zip.start_file("schematic.nbt", SimpleFileOptions::default()).map_err(|e| e.to_string())?;
                zip.write_all(&nbt_gz).map_err(|e| e.to_string())?;
                zip.finish().map_err(|e| e.to_string())?.into_inner()
            }
        };
        std::fs::write(dest, &out).map_err(|e| format!("{}: {e}", dest.display()))
    }
}

fn extract_nbt(bytes: &[u8]) -> Result<(Vec<u8>, Container), String> {
    if bytes.starts_with(b"PK\x03\x04") {
        let mut archive = zip::ZipArchive::new(Cursor::new(bytes)).map_err(|e| format!("ZIP inválido: {e}"))?;
        let name = (0..archive.len())
            .map(|i| archive.by_index(i).map(|f| f.name().to_string()))
            .collect::<Result<Vec<_>, _>>()
            .map_err(|e| e.to_string())?
            .into_iter()
            .find(|n| n.ends_with(".nbt"))
            .ok_or_else(|| "ZIP não contém arquivo .nbt".to_string())?;
        let mut entry = archive.by_name(&name).map_err(|e| e.to_string())?;
        let mut data = Vec::new();
        entry.read_to_end(&mut data).map_err(|e| e.to_string())?;
        if data.starts_with(b"\x1f\x8b") {
            let mut dec = GzDecoder::new(&data[..]);
            let mut raw = Vec::new();
            dec.read_to_end(&mut raw).map_err(|e| format!("gzip inválido: {e}"))?;
            return Ok((raw, Container::Zip));
        }
        return Ok((data, Container::Zip));
    }
    if bytes.starts_with(b"\x1f\x8b") {
        let mut dec = GzDecoder::new(bytes);
        let mut raw = Vec::new();
        dec.read_to_end(&mut raw).map_err(|e| format!("gzip inválido: {e}"))?;
        return Ok((raw, Container::Gzip));
    }
    Ok((bytes.to_vec(), Container::Raw))
}

fn collect_materials(root: &Compound) -> Vec<String> {
    let mut set = HashSet::new();
    if let Some(Value::Compound(regions)) = root.get("Regions") {
        for region_val in regions.values() {
            let Some(region) = as_compound(region_val) else { continue };
            let Some(Value::List(palette)) = region.get("BlockStatePalette") else { continue };
            for entry in palette {
                if let Some(name) = as_compound(entry).and_then(|m| m.get("Name")).and_then(as_str) {
                    if !is_air(name) {
                        set.insert(name.to_string());
                    }
                }
            }
        }
    }
    let mut list: Vec<String> = set.into_iter().collect();
    list.sort();
    list
}

/// Decodifica `BlockStates` e devolve a quantidade de blocos por indice da paleta.
pub fn region_block_counts(region: &Compound) -> Option<Vec<u64>> {
    let Value::List(palette) = region.get("BlockStatePalette")? else { return None };
    let Value::LongArray(states) = region.get("BlockStates")? else { return None };
    let bits = palette_bits(palette.len());
    let mut counts = vec![0u64; palette.len()];
    let mask = (1u64 << bits) - 1;
    let total_bits = states.len() * 64;
    let blocks = total_bits / bits;
    for i in 0..blocks {
        let start = i * bits;
        let word = start / 64;
        let offset = start % 64;
        let mut val = ((states[word] as u64) >> offset) as u64;
        if offset + bits > 64 {
            val |= ((states[word + 1] as u64) << (64 - offset)) as u64;
        }
        let idx = (val & mask) as usize;
        if idx < counts.len() {
            counts[idx] += 1;
        }
    }
    Some(counts)
}

/// Geometria de uma regiao: voxels (x, y, z, indice_na_paleta), posicao e tamanho.
pub struct RegionVoxels {
    pub voxels: Vec<(i32, i32, i32, usize)>,
    pub position: [i32; 3],
    pub size: [i32; 3],
}

/// Decodifica `BlockStates` em coordenadas voxels, no mesmo layout do Litematica:
/// `idx = x + z * size_x + y * size_x * size_z`.
pub fn region_voxels(region: &Compound) -> Option<RegionVoxels> {
    let Value::List(palette) = region.get("BlockStatePalette")? else { return None };
    let Value::LongArray(states) = region.get("BlockStates")? else { return None };
    let position = int3(region.get("Position"), [0, 0, 0]);
    let raw_size = int3(region.get("Size"), [0, 0, 0]);
    let sx = raw_size[0].abs().max(1);
    let sz = raw_size[2].abs().max(1);
    let bits = palette_bits(palette.len());

    let is_air: Vec<bool> = palette
        .iter()
        .map(|e| {
            as_compound(e)
                .and_then(|m| m.get("Name"))
                .and_then(as_str)
                .map(is_air)
                .unwrap_or(false)
        })
        .collect();

    let total = states.len() * 64 / bits;
    let layer = (sx * sz) as usize;
    let mut voxels = Vec::new();
    for i in 0..total {
        let start = i * bits;
        let word = start / 64;
        let offset = start % 64;
        let mut val = ((states[word] as u64) >> offset) as u64;
        if offset + bits > 64 {
            val |= ((states[word + 1] as u64) << (64 - offset)) as u64;
        }
        let idx = (val & ((1u64 << bits) - 1)) as usize;
        if idx >= palette.len() || is_air[idx] {
            continue;
        }
        let y = i / layer;
        let rem = i % layer;
        let z = (rem / sx as usize) as i32;
        let x = (rem % sx as usize) as i32;
        voxels.push((x as i32, y as i32, z as i32, idx));
    }
    Some(RegionVoxels {
        voxels,
        position,
        size: raw_size,
    })
}

pub fn int3(v: Option<&Value>, default: [i32; 3]) -> [i32; 3] {
    let Some(Value::Compound(m)) = v else { return default };
    [
        m.get("x").and_then(|v| v.as_i64()).unwrap_or(default[0] as i64) as i32,
        m.get("y").and_then(|v| v.as_i64()).unwrap_or(default[1] as i64) as i32,
        m.get("z").and_then(|v| v.as_i64()).unwrap_or(default[2] as i64) as i32,
    ]
}

/// Conta blocos nao-ar a partir do BlockStates e do tamanho da paleta.
fn count_non_air_blocks(region: &Compound) -> Option<i32> {
    let Value::List(palette) = region.get("BlockStatePalette")? else { return None };
    let counts = region_block_counts(region)?;
    let sum: u64 = counts
        .iter()
        .zip(palette.iter())
        .filter(|(_, e)| {
            !as_compound(e)
                .and_then(|m| m.get("Name"))
                .and_then(as_str)
                .map(is_air)
                .unwrap_or(false)
        })
        .map(|(c, _)| *c)
        .sum();
    i32::try_from(sum).ok()
}

fn palette_bits(len: usize) -> usize {
    (usize::BITS - (len.saturating_sub(1)).leading_zeros()).max(4) as usize
}

pub fn as_compound(v: &Value) -> Option<&Compound> {
    match v {
        Value::Compound(m) => Some(m),
        _ => None,
    }
}

fn as_compound_mut(v: &mut Value) -> Option<&mut Compound> {
    match v {
        Value::Compound(m) => Some(m),
        _ => None,
    }
}

pub fn as_str(v: &Value) -> Option<&str> {
    match v {
        Value::String(s) => Some(s),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn example_path() -> PathBuf {
        crate::project_root().join("Casa Medieval 1.litematic")
    }

    #[test]
    fn load_example_and_replace() {
        let catalog = Catalog::load();
        let schem = Schematic::load(&example_path()).expect("carregar exemplo");
        assert_eq!(schem.display_name, "Casa Medieval 1");
        assert_eq!(schem.container, Container::Gzip);
        assert_eq!(schem.materials.len(), 31, "32 entradas menos air");
        assert!(schem.materials.contains(&"minecraft:stone_bricks".to_string()));

        let mut edited = schem;
        edited.set_replacement("minecraft:stone_bricks", Some("minecraft:deepslate_bricks"));
        assert_eq!(edited.replacement_count(), 1);

        let out = std::env::temp_dir().join("litematic_editor_test.litematic");
        edited.write_to(&out, &catalog).expect("salvar");

        let reloaded = Schematic::load(&out).expect("relcar");
        assert!(!reloaded.materials.contains(&"minecraft:stone_bricks".to_string()));
        assert!(reloaded.materials.contains(&"minecraft:deepslate_bricks".to_string()));

        let orig_regions = as_compound(&edited.root["Regions"]).unwrap();
        let new_regions = as_compound(&reloaded.root["Regions"]).unwrap();
        let orig_region = as_compound(&orig_regions["Casa Medieval 1"]).unwrap();
        let new_region = as_compound(&new_regions["Casa Medieval 1"]).unwrap();
        assert_eq!(orig_region["BlockStates"], new_region["BlockStates"], "BlockStates preservados");
        assert_eq!(orig_region["TileEntities"], new_region["TileEntities"], "TileEntities preservados");
        let _ = std::fs::remove_file(&out);
    }

    #[test]
    fn properties_and_tile_entities_adjusted() {
        let catalog = Catalog::load();
        let mut schem = Schematic::load(&example_path()).unwrap();
        schem.set_replacement("minecraft:campfire", Some("minecraft:chest"));
        let out = std::env::temp_dir().join("litematic_editor_test_te.litematic");
        schem.write_to(&out, &catalog).unwrap();
        let reloaded = Schematic::load(&out).unwrap();
        let region = as_compound(&as_compound(&reloaded.root["Regions"]).unwrap()["Casa Medieval 1"]).unwrap();
        // Chest tem propriedades facing/type/waterlogged; as duas fogueiras viraram baús
        let Value::List(palette) = &region["BlockStatePalette"] else { panic!() };
        let chests: Vec<_> = palette
            .iter()
            .filter(|e| as_compound(e).unwrap()["Name"] == Value::String("minecraft:chest".into()))
            .collect();
        assert_eq!(chests.len(), 2);
        for c in chests {
            assert!(as_compound(c).unwrap().contains_key("Properties"));
        }
        let _ = std::fs::remove_file(&out);
    }

    #[test]
    fn palette_bits_are_minimum_four() {
        assert_eq!(palette_bits(0), 4);
        assert_eq!(palette_bits(1), 4);
        assert_eq!(palette_bits(16), 4);
        assert_eq!(palette_bits(17), 5);
        assert_eq!(palette_bits(108), 7);
    }
}
