use std::collections::HashMap;

use egui::{ColorImage, TextureHandle, TextureOptions};
use serde::Deserialize;

pub const BLOCKS_JSON: &str = include_str!("../../../assets/blocks.json");
pub const ICONS_BIN: &[u8] = include_bytes!("../../../assets/icons.bin");
pub const WINDOW_ICON_PNG: &[u8] = include_bytes!("../../../assets/window_icon.png");

#[derive(Clone, Debug, Deserialize)]
pub struct BlockDef {
    pub id: String,
    pub en: String,
    pub pt: String,
    /// Propriedades permitidas e valores possiveis (o primeiro valor e o padrao).
    #[serde(default)]
    pub p: HashMap<String, Vec<String>>,
}

impl BlockDef {
    pub fn name(&self, pt_br: bool) -> &str {
        if pt_br {
            &self.pt
        } else {
            &self.en
        }
    }

    pub fn short_id(&self) -> &str {
        self.id.strip_prefix("minecraft:").unwrap_or(&self.id)
    }

    #[allow(dead_code)]
    pub fn default_properties(&self) -> HashMap<String, String> {
        self.p
            .iter()
            .filter_map(|(k, vals)| vals.first().map(|v| (k.clone(), v.clone())))
            .collect()
    }

    /// Ajusta as propriedades de uma entrada da paleta ao substituir este bloco.
    /// Preserva propriedades compativeis (mesma chave e valor valido) e completa
    /// as obrigatorias ausentes com valores padrao validos.
    pub fn adjust_properties(&self, current: Option<&HashMap<String, String>>) -> Option<HashMap<String, String>> {
        if self.p.is_empty() {
            return None;
        }
        let mut out = HashMap::new();
        for (key, allowed) in &self.p {
            if let Some(cur) = current.and_then(|m| m.get(key)) {
                if allowed.contains(cur) {
                    out.insert(key.clone(), cur.clone());
                    continue;
                }
            }
            if let Some(first) = allowed.first() {
                out.insert(key.clone(), first.clone());
            }
        }
        Some(out)
    }
}

pub struct Catalog {
    pub blocks: Vec<BlockDef>,
    by_id: HashMap<String, usize>,
    icon_bytes: HashMap<String, &'static [u8]>,
}

impl Catalog {
    pub fn load() -> Self {
        let blocks: Vec<BlockDef> = serde_json::from_str(BLOCKS_JSON).expect("blocks.json invalido");
        let by_id: HashMap<String, usize> = blocks
            .iter()
            .enumerate()
            .map(|(i, b)| (b.id.clone(), i))
            .collect();

        // Formato do pacote: "LITPACK1" (8 bytes) + u32 quantidade + entradas
        // [u32 len nome][nome utf-8][u32 len png][png]
        let mut icon_bytes = HashMap::new();
        let mut pos = 12usize;
        if ICONS_BIN.len() >= 12 && &ICONS_BIN[..8] == b"LITPACK1" {
            let count = u32::from_le_bytes(ICONS_BIN[8..12].try_into().unwrap()) as usize;
            for _ in 0..count {
                if pos + 4 > ICONS_BIN.len() {
                    break;
                }
                let nlen = u32::from_le_bytes(ICONS_BIN[pos..pos + 4].try_into().unwrap()) as usize;
                pos += 4;
                if pos + nlen + 4 > ICONS_BIN.len() {
                    break;
                }
                let name = std::str::from_utf8(&ICONS_BIN[pos..pos + nlen]).unwrap_or("");
                pos += nlen;
                let plen = u32::from_le_bytes(ICONS_BIN[pos..pos + 4].try_into().unwrap()) as usize;
                pos += 4;
                if pos + plen > ICONS_BIN.len() {
                    break;
                }
                icon_bytes.insert(name.to_string(), &ICONS_BIN[pos..pos + plen]);
                pos += plen;
            }
        }

        Self { blocks, by_id, icon_bytes }
    }

    pub fn get(&self, id: &str) -> Option<&BlockDef> {
        self.by_id.get(id).map(|&i| &self.blocks[i])
    }

    pub fn index_of(&self, id: &str) -> Option<usize> {
        self.by_id.get(id).copied()
    }

    pub fn icon(&self, id: &str) -> Option<&'static [u8]> {
        self.icon_bytes.get(id).copied()
    }

    pub fn display_name(&self, id: &str, pt_br: bool) -> String {
        match self.get(id) {
            Some(b) => b.name(pt_br).to_string(),
            None => id
                .strip_prefix("minecraft:")
                .unwrap_or(id)
                .split('_')
                .map(|w| {
                    let mut c = w.chars();
                    match c.next() {
                        Some(first) => first.to_uppercase().collect::<String>() + c.as_str(),
                        None => String::new(),
                    }
                })
                .collect::<Vec<_>>()
                .join(" "),
        }
    }

    /// Busca por nome em PT-BR, EN ou ID tecnico, ignorando acentos e case.
    pub fn search<'a>(&'a self, query: &str, pt_br: bool) -> Vec<&'a BlockDef> {
        let q = fold(query);
        if q.is_empty() {
            return self.blocks.iter().collect();
        }
        let mut scored: Vec<(u8, &BlockDef)> = Vec::new();
        for b in &self.blocks {
            let id = fold(b.short_id());
            let en = fold(&b.en);
            let pt = fold(&b.pt);
            let rank = if id == q || en == q || pt == q {
                0
            } else if id.starts_with(&q) || en.to_lowercase().starts_with(&q) || pt.to_lowercase().starts_with(&q) {
                1
            } else if id.contains(&q) || en.to_lowercase().contains(&q) || pt.to_lowercase().contains(&q) {
                2
            } else {
                continue;
            };
            scored.push((rank, b));
        }
        scored.sort_by_key(|(rank, b)| (*rank, b.name(pt_br).to_string()));
        scored.into_iter().map(|(_, b)| b).collect()
    }
}

fn fold(s: &str) -> String {
    s.chars()
        .filter(|c| !c.is_whitespace())
        .map(|c| match c {
            'á' | 'à' | 'ã' | 'â' | 'ä' => 'a',
            'é' | 'è' | 'ê' | 'ë' => 'e',
            'í' | 'ì' | 'î' | 'ï' => 'i',
            'ó' | 'ò' | 'õ' | 'ô' | 'ö' => 'o',
            'ú' | 'ù' | 'û' | 'ü' => 'u',
            'ç' => 'c',
            'ñ' => 'n',
            _ => c.to_ascii_lowercase(),
        })
        .collect()
}

/// Cache de texturas de icones por ID de bloco.
pub struct Icons {
    cache: HashMap<String, TextureHandle>,
}

impl Icons {
    pub fn new() -> Self {
        Self { cache: HashMap::new() }
    }

    pub fn get(&mut self, ctx: &egui::Context, catalog: &Catalog, id: &str) -> Option<TextureHandle> {
        if let Some(tex) = self.cache.get(id) {
            return Some(tex.clone());
        }
        let png = catalog.icon(id)?;
        let decoded = image::load_from_memory(png).ok()?.to_rgba8();
        let (w, h) = decoded.dimensions();
        let image = ColorImage::from_rgba_unmultiplied([w as usize, h as usize], decoded.as_raw());
        let tex = ctx.load_texture(format!("icon:{id}"), image, TextureOptions::LINEAR);
        self.cache.insert(id.to_string(), tex.clone());
        Some(tex)
    }
}

/// Blocos que possuem Block Entity (TileEntity) no Minecraft Java.
/// Usado para decidir o que fazer com TileEntities ao substituir um bloco.
pub fn is_block_entity_block(id: &str) -> bool {
    let short = id.strip_prefix("minecraft:").unwrap_or(id);
    if matches!(
        short,
        "campfire"
            | "soul_campfire"
            | "beacon"
            | "beehive"
            | "bee_nest"
            | "brewing_stand"
            | "furnace"
            | "blast_furnace"
            | "smoker"
            | "dispenser"
            | "dropper"
            | "hopper"
            | "jukebox"
            | "note_block"
            | "command_block"
            | "chain_command_block"
            | "repeating_command_block"
            | "spawner"
            | "trial_spawner"
            | "vault"
            | "conduit"
            | "bell"
            | "lectern"
            | "crafter"
            | "chiseled_bookshelf"
            | "decorated_pot"
            | "flower_pot"
            | "structure_block"
            | "jigsaw"
            | "end_gateway"
            | "creaking_heart"
            | "dried_ghast"
            | "trapped_chest"
            | "ender_chest"
            | "chest"
            | "barrel"
            | "copper_chest"
            | "exposed_copper_chest"
            | "weathered_copper_chest"
            | "oxidized_copper_chest"
            | "copper_golem_statue"
            | "exposed_copper_golem_statue"
            | "weathered_copper_golem_statue"
            | "oxidized_copper_golem_statue"
    ) {
        return true;
    }
    short.ends_with("_shulker_box")
        || short.ends_with("_sign")
        || short.ends_with("_hanging_sign")
        || short.ends_with("_banner")
        || short.ends_with("_wall_banner")
        || short.ends_with("_head")
        || short.ends_with("_wall_head")
        || short.ends_with("_skull")
        || short.ends_with("_wall_skull")
        || short.ends_with("_bed")
        || short == "bed"
}

pub fn is_air(id: &str) -> bool {
    matches!(id, "minecraft:air" | "minecraft:cave_air" | "minecraft:void_air")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn icons_are_embedded_and_decodable() {
        let cat = Catalog::load();
        assert_eq!(cat.blocks.len(), 1311);
        assert_eq!(cat.icon_bytes.len(), 1311);
        for id in ["minecraft:acacia_button", "minecraft:chest", "minecraft:stone_bricks", "minecraft:brittle_ice"] {
            let png = cat.icon(id).expect("icone ausente");
            let img = image::load_from_memory(png).expect("png invalido").to_rgba8();
            assert_eq!(img.dimensions(), (48, 48));
        }
        assert!(cat.icon("minecraft:nao_existe").is_none());
    }
}
