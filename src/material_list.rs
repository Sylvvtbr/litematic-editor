use std::collections::BTreeMap;
use std::path::Path;

use fastnbt::Value;
use serde::{Deserialize, Serialize};

use crate::catalog::is_air;
use crate::i18n::Lang;
use crate::litematic::{as_compound, as_str, Compound, Schematic};

/// Formato de exportacao de lista de materiais do Litematica.
#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq)]
pub struct MaterialList {
    pub name: String,
    pub items: Vec<MaterialEntry>,
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct MaterialEntry {
    pub id: String,
    pub count: u64,
}

impl MaterialList {
    pub fn from_json_str(s: &str) -> Result<Self, String> {
        serde_json::from_str(s).map_err(|e| format!("JSON inválido: {e}"))
    }

    pub fn from_file(path: &Path) -> Result<Self, String> {
        let text = std::fs::read_to_string(path).map_err(|e| format!("{}: {e}", path.display()))?;
        Self::from_json_str(&text)
    }

    pub fn to_json_string(&self) -> Result<String, String> {
        serde_json::to_string_pretty(self).map_err(|e| e.to_string())
    }

    /// Gera a lista de materiais a partir da schematic, aplicando as substituicoes
    /// definidas pelo usuario e as regras de contagem de itens do Litematica
    /// (portas, lajes duplas, velas, neve, etc.).
    pub fn from_schematic(schem: &Schematic) -> Self {
        let mut counts: BTreeMap<String, u64> = BTreeMap::new();
        let Some(Value::Compound(regions)) = schem.root.get("Regions") else {
            return Self { name: schem.display_name.clone(), items: Vec::new() };
        };

        for region in regions.values() {
            let Some(region) = as_compound(region) else { continue };
            let Some(per_palette) = crate::litematic::region_block_counts(region) else { continue };
            let Some(Value::List(palette)) = region.get("BlockStatePalette") else { continue };

            for (idx, block_count) in per_palette.iter().enumerate() {
                if *block_count == 0 || idx >= palette.len() {
                    continue;
                }
                let Some(entry) = as_compound(&palette[idx]) else { continue };
                let Some(raw_id) = entry.get("Name").and_then(as_str) else { continue };
                let id = schem.replacements.get(raw_id).map(|s| s.as_str()).unwrap_or(raw_id);
                let props = entry.get("Properties").and_then(as_compound);

                for (item_id, multiplier) in items_for_state(id, props) {
                    if multiplier > 0 {
                        *counts.entry(item_id).or_insert(0) += block_count * multiplier;
                    }
                }
            }
        }

        let mut items: Vec<MaterialEntry> = counts
            .into_iter()
            .filter(|(_, c)| *c > 0)
            .map(|(id, count)| MaterialEntry { id, count })
            .collect();
        items.sort_by(|a, b| a.id.cmp(&b.id));

        Self { name: schem.display_name.clone(), items }
    }

    #[allow(dead_code)]
    pub fn total(&self) -> u64 {
        self.items.iter().map(|i| i.count).sum()
    }
}

fn prop<'a>(props: Option<&'a Compound>, key: &str) -> Option<&'a str> {
    props?.get(key).and_then(as_str)
}

fn count_true_directions(props: Option<&Compound>) -> u64 {
    ["up", "down", "north", "south", "east", "west"]
        .iter()
        .filter(|dir| prop(props, dir) == Some("true"))
        .count() as u64
}

/// Converte um estado de bloco nos itens (e quantidades) necessarios para construi-lo,
/// seguindo `MaterialCache.java` e `ItemUtils.java` do Litematica.
fn items_for_state(id: &str, props: Option<&Compound>) -> Vec<(String, u64)> {
    if is_air(id) {
        return Vec::new();
    }
    let short = id.strip_prefix("minecraft:").unwrap_or(id);
    let p = |k: &str| prop(props, k);

    // Blocos que nao exigem item para construir
    if matches!(
        short,
        "piston_head" | "moving_piston" | "nether_portal" | "end_portal" | "end_gateway"
    ) {
        return Vec::new();
    }
    if matches!(short, "water" | "lava") && p("level").unwrap_or("0") != "0" {
        return Vec::new();
    }
    // Portas e camas: metade superior/cabeca nao adiciona item
    if (short.ends_with("_door") || short == "door") && p("half") == Some("upper") {
        return Vec::new();
    }
    if (short.ends_with("_bed") || short == "bed") && p("part") == Some("head") {
        return Vec::new();
    }
    // Plantas altas: metade superior nao adiciona item
    if matches!(
        short,
        "sunflower"
            | "lilac"
            | "rose_bush"
            | "peony"
            | "tall_grass"
            | "large_fern"
            | "tall_seagrass"
            | "sweet_berry_bush"
            | "big_dripleaf"
            | "cave_vines_plant"
    ) && p("half") == Some("upper")
    {
        return Vec::new();
    }

    // Substituicoes de item do Litematica
    match short {
        "farmland" => return vec![("minecraft:dirt".into(), 1)],
        "water" => return vec![("minecraft:water_bucket".into(), 1)],
        "lava" => return vec![("minecraft:lava_bucket".into(), 1)],
        _ => {}
    }

    // Vasos com planta exigem o vaso + a planta
    if let Some(plant) = short.strip_prefix("potted_") {
        return vec![
            ("minecraft:flower_pot".into(), 1),
            (format!("minecraft:{plant}"), 1),
        ];
    }

    let mut multiplier = 1u64;
    if short.ends_with("_slab") && p("type") == Some("double") {
        multiplier = 2;
    } else if short == "snow" {
        multiplier = p("layers").and_then(|v| v.parse().ok()).unwrap_or(1).max(1);
    } else if short == "turtle_egg" {
        multiplier = p("eggs").and_then(|v| v.parse().ok()).unwrap_or(1).max(1);
    } else if short == "sea_pickle" {
        multiplier = p("pickles").and_then(|v| v.parse().ok()).unwrap_or(1).max(1);
    } else if (short == "candle" || short.ends_with("_candle")) && !short.ends_with("_candle_cake") {
        multiplier = p("candles").and_then(|v| v.parse().ok()).unwrap_or(1).max(1);
    } else if short == "glow_lichen" || short == "sculk_vein" {
        multiplier = count_true_directions(props).max(1);
    }

    vec![(id.to_string(), multiplier)]
}

/// Decompõe uma quantidade em Shulkerboxes (27 stacks de 64 = 1728 itens),
/// Stacks (64) e itens soltos, no formato do exemplo:
/// `4 Shulkerbox + 1 Stack + 1 item = 6977`
pub fn stack_breakdown(total: u64, lang: Lang) -> String {
    const SHULKER: u64 = 27 * 64;
    const STACK: u64 = 64;

    let shulkers = total / SHULKER;
    let rem = total % SHULKER;
    let stacks = rem / STACK;
    let items = rem % STACK;

    let mut parts: Vec<String> = Vec::new();
    let pt = lang == Lang::PtBr;
    if shulkers > 0 {
        parts.push(if pt {
            format!("{shulkers} Shulkerbox")
        } else if shulkers == 1 {
            "1 Shulker Box".to_string()
        } else {
            format!("{shulkers} Shulker Boxes")
        });
    }
    if stacks > 0 {
        parts.push(if pt {
            format!("{stacks} Stack")
        } else if stacks == 1 {
            "1 Stack".to_string()
        } else {
            format!("{stacks} Stacks")
        });
    }
    if items > 0 {
        parts.push(if pt {
            if items == 1 { "1 item".to_string() } else { format!("{items} itens") }
        } else if items == 1 {
            "1 item".to_string()
        } else {
            format!("{items} items")
        });
    }
    if parts.is_empty() {
        parts.push(if pt { "0 itens".into() } else { "0 items".into() });
    }
    format!("{} = {total}", parts.join(" + "))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::PathBuf;

    fn example_dir() -> PathBuf {
        PathBuf::from(env!("CARGO_MANIFEST_DIR"))
    }

    #[test]
    fn exported_list_matches_litematica_json() {
        let schem = Schematic::load(&example_dir().join("Casa Medieval 1.litematic")).unwrap();
        let exported = MaterialList::from_schematic(&schem);
        let expected = MaterialList::from_file(&example_dir().join("Casa Medieval 1.json")).unwrap();

        let a: BTreeMap<_, _> = exported.items.iter().map(|e| (&e.id, e.count)).collect();
        let b: BTreeMap<_, _> = expected.items.iter().map(|e| (&e.id, e.count)).collect();
        assert_eq!(a, b, "contagem de itens deve bater com o JSON do Litematica");
        assert_eq!(exported.total(), 2114);
    }

    #[test]
    fn replacement_reflects_in_exported_json() {
        let mut schem = Schematic::load(&example_dir().join("Casa Medieval 1.litematic")).unwrap();
        schem.set_replacement("minecraft:cobblestone", Some("minecraft:deepslate"));
        let exported = MaterialList::from_schematic(&schem);
        assert!(!exported.items.iter().any(|e| e.id == "minecraft:cobblestone"));
        assert!(exported.items.iter().any(|e| e.id == "minecraft:deepslate" && e.count == 80));
    }

    #[test]
    fn stack_breakdown_example() {
        assert_eq!(
            stack_breakdown(6977, Lang::PtBr),
            "4 Shulkerbox + 1 Stack + 1 item = 6977"
        );
        assert_eq!(stack_breakdown(64, Lang::En), "1 Stack = 64");
        assert_eq!(stack_breakdown(0, Lang::PtBr), "0 itens = 0");
    }
}
