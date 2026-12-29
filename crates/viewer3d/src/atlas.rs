use litematic_core::catalog::{Catalog, BLOCKS_JSON};
use serde::Deserialize;

pub const ATLAS_PNG: &[u8] = include_bytes!("../../../assets/block_atlas.png");
pub const BLOCK_TEXTURES_JSON: &str = include_str!("../../../assets/block_textures.json");

#[derive(Deserialize)]
struct AtlasData {
    tile: u32,
    atlas: [u32; 2],
    tiles_per_row: u32,
    blocks: std::collections::HashMap<String, [u16; 6]>,
}

/// Atlas RGBA e tabela de faces [up, down, north, south, east, west] por bloco.
pub struct Atlas {
    pub rgba: Vec<u8>,
    pub width: u32,
    pub height: u32,
    /// 6 indices de tile por indice do catalogo (mesma ordem de `Catalog::blocks`).
    pub face_tiles: Vec<[u16; 6]>,
    tile_alpha: Vec<f32>,
}

impl Atlas {
    pub fn load(catalog: &Catalog) -> Self {
        let data: AtlasData = serde_json::from_str(BLOCK_TEXTURES_JSON).expect("block_textures.json invalido");
        let img = image::load_from_memory(ATLAS_PNG).expect("block_atlas.png invalido").to_rgba8();
        let (width, height) = img.dimensions();
        assert_eq!([width, height], data.atlas);
        let fallback = data.blocks.get("minecraft:stone").copied().unwrap_or([0; 6]);
        let face_tiles = catalog
            .blocks
            .iter()
            .map(|b| data.blocks.get(&b.id).copied().unwrap_or(fallback))
            .collect();
        let _ = data.tile;
        let _ = data.tiles_per_row;
        let mut atlas = Self {
            rgba: img.as_raw().to_vec(),
            width,
            height,
            face_tiles,
            tile_alpha: Vec::new(),
        };
        let n_tiles = (width / 16 * height / 16) as usize;
        atlas.tile_alpha = (0..n_tiles).map(|t| atlas.compute_alpha(t as u16)).collect();
        atlas
    }

    /// Textura de aparência 1311×3 RGBA8 para lookup no shader.
    /// Linha 0 = [up, down], linha 1 = [north, south], linha 2 = [east, west].
    /// Cada tile e codificado em 2 bytes (lo, hi).
    pub fn appearance_bytes(&self) -> Vec<u8> {
        let n = self.face_tiles.len() as usize;
        let mut out = vec![0u8; n * 3 * 4];
        for (i, faces) in self.face_tiles.iter().enumerate() {
            for (row, pair) in [[faces[0], faces[1]], [faces[2], faces[3]], [faces[4], faces[5]]].into_iter().enumerate() {
                let base = (row * n + i) * 4;
                out[base] = (pair[0] & 0xff) as u8;
                out[base + 1] = (pair[0] >> 8) as u8;
                out[base + 2] = (pair[1] & 0xff) as u8;
                out[base + 3] = (pair[1] >> 8) as u8;
            }
        }
        out
    }

    fn compute_alpha(&self, tile: u16) -> f32 {
        let tpr = (self.width / 16) as u16;
        let x = (tile % tpr) as u32 * 16;
        let y = (tile / tpr) as u32 * 16;
        let mut sum = 0u32;
        for py in y..y + 16 {
            for px in x..x + 16 {
                let idx = ((py * self.width + px) * 4 + 3) as usize;
                sum += self.rgba.get(idx).copied().unwrap_or(255) as u32;
            }
        }
        sum as f32 / (256.0 * 255.0)
    }

    /// Verdadeiro se alguma face do bloco tiver alpha < 0.98 (vidro, agua, folhas, etc.).
    pub fn is_transparent(&self, block_idx: usize) -> bool {
        self.face_tiles.get(block_idx).map(|faces| {
            faces.iter().any(|&t| self.tile_alpha.get(t as usize).copied().unwrap_or(1.0) < 0.98)
        }).unwrap_or(false)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn atlas_covers_all_catalog_blocks() {
        let catalog = Catalog::load();
        let atlas = Atlas::load(&catalog);
        assert_eq!(atlas.face_tiles.len(), catalog.blocks.len());
        assert_eq!(atlas.appearance_bytes().len(), catalog.blocks.len() * 3 * 4);
        // Texturas de blocos conhecidos devem ser diferentes entre si
        let stone = catalog.index_of("minecraft:stone_bricks").unwrap();
        let grass = catalog.index_of("minecraft:grass_block").unwrap();
        assert_ne!(atlas.face_tiles[stone], atlas.face_tiles[grass]);
        assert!(atlas.is_transparent(catalog.index_of("minecraft:glass").unwrap()));
        assert!(!atlas.is_transparent(stone));
    }
}

#[allow(dead_code)]
const _: &str = BLOCKS_JSON;
