use std::collections::HashMap;
use std::fs;
use std::path::Path;

use glow::HasContext;
use image::{ImageBuffer, Rgba, RgbaImage};

use super::block_fallbacks::generate_fallback_tile;
use super::{ATLAS_GRID, ATLAS_SIZE, TILE_SIZE};
use crate::domain::block::BlockId;
use crate::domain::texture_atlas::{BlockFace, TextureUvProvider, UvRect};

pub struct TextureAtlas {
    pub texture: glow::Texture,
    uvs: HashMap<(BlockId, BlockFace), UvRect>,
}

impl TextureUvProvider for TextureAtlas {
    #[inline]
    fn get_uv(&self, block: BlockId, face: BlockFace) -> UvRect {
        self.uvs.get(&(block, face)).copied().unwrap_or(UvRect {
            u_min: 0.0,
            v_min: 0.0,
            u_max: 1.0 / ATLAS_GRID as f32,
            v_max: 1.0 / ATLAS_GRID as f32,
        })
    }
}

pub struct AtlasBuilder {
    tiles: Vec<(String, RgbaImage)>,
    tile_indices: HashMap<String, u32>,
    mappings: HashMap<(BlockId, BlockFace), String>,
}

impl AtlasBuilder {
    pub fn new() -> Self {
        Self {
            tiles: Vec::new(),
            tile_indices: HashMap::new(),
            mappings: HashMap::new(),
        }
    }

    /// Registra uma textura 16x16 de `assets/textures/blocks/<name>.png` (ou cria fallback procedural)
    pub fn register_tile(&mut self, name: &str, base_dir: &Path) {
        if self.tile_indices.contains_key(name) {
            return;
        }
        let path = base_dir.join(format!("{}.png", name));
        let img = if path.exists() {
            image::open(&path)
                .map(|i| {
                    image::imageops::resize(
                        &i.to_rgba8(),
                        TILE_SIZE,
                        TILE_SIZE,
                        image::imageops::FilterType::Nearest,
                    )
                })
                .unwrap_or_else(|_| generate_fallback_tile(name))
        } else {
            let fallback = generate_fallback_tile(name);
            let _ = fs::create_dir_all(base_dir);
            let _ = fallback.save(&path); // Salva template .png para fácil edição externa
            fallback
        };

        let idx = self.tiles.len() as u32;
        self.tile_indices.insert(name.to_string(), idx);
        self.tiles.push((name.to_string(), img));
    }

    pub fn map_all_faces(&mut self, block: BlockId, tile_name: &str) {
        for face in [
            BlockFace::Top,
            BlockFace::Bottom,
            BlockFace::North,
            BlockFace::South,
            BlockFace::West,
            BlockFace::East,
        ] {
            self.mappings.insert((block, face), tile_name.to_string());
        }
    }

    pub fn map_face(&mut self, block: BlockId, face: BlockFace, tile_name: &str) {
        self.mappings.insert((block, face), tile_name.to_string());
    }

    /// Constrói o Texture Atlas com mipmaps manuais por tile (evita texture bleeding)
    pub unsafe fn build(self, gl: &glow::Context) -> Result<TextureAtlas, String> {
        let mut uvs = HashMap::new();
        let inv_grid = 1.0 / ATLAS_GRID as f32;
        // Pequeno inset evita sangramento de borda em ponto flutuante
        let eps = 0.0005;

        for ((block, face), tile_name) in &self.mappings {
            if let Some(&idx) = self.tile_indices.get(tile_name) {
                let gx = (idx % ATLAS_GRID) as f32;
                let gy = (idx / ATLAS_GRID) as f32;
                uvs.insert(
                    (*block, *face),
                    UvRect {
                        u_min: gx * inv_grid + eps,
                        v_min: gy * inv_grid + eps,
                        u_max: (gx + 1.0) * inv_grid - eps,
                        v_max: (gy + 1.0) * inv_grid - eps,
                    },
                );
            }
        }

        let texture = gl.create_texture()?;
        gl.bind_texture(glow::TEXTURE_2D, Some(texture));
        gl.tex_parameter_i32(
            glow::TEXTURE_2D,
            glow::TEXTURE_MIN_FILTER,
            glow::NEAREST_MIPMAP_LINEAR as i32,
        );
        gl.tex_parameter_i32(
            glow::TEXTURE_2D,
            glow::TEXTURE_MAG_FILTER,
            glow::NEAREST as i32,
        );
        gl.tex_parameter_i32(
            glow::TEXTURE_2D,
            glow::TEXTURE_WRAP_S,
            glow::CLAMP_TO_EDGE as i32,
        );
        gl.tex_parameter_i32(
            glow::TEXTURE_2D,
            glow::TEXTURE_WRAP_T,
            glow::CLAMP_TO_EDGE as i32,
        );

        // Gera 5 níveis de mipmap manuais (16x16 -> 8x8 -> 4x4 -> 2x2 -> 1x1 por tile)
        let max_level = 4i32;
        gl.tex_parameter_i32(glow::TEXTURE_2D, glow::TEXTURE_MAX_LEVEL, max_level);

        let mut current_tiles: Vec<RgbaImage> =
            self.tiles.into_iter().map(|(_, img)| img).collect();

        for level in 0..=max_level {
            let tile_dim = TILE_SIZE >> level;
            let atlas_dim = ATLAS_SIZE >> level;
            let mut atlas_img: RgbaImage = ImageBuffer::new(atlas_dim, atlas_dim);

            for (idx, tile) in current_tiles.iter().enumerate() {
                let gx = (idx as u32 % ATLAS_GRID) * tile_dim;
                let gy = (idx as u32 / ATLAS_GRID) * tile_dim;
                image::imageops::replace(&mut atlas_img, tile, gx as i64, gy as i64);
            }

            gl.tex_image_2d(
                glow::TEXTURE_2D,
                level,
                glow::RGBA as i32,
                atlas_dim as i32,
                atlas_dim as i32,
                0,
                glow::RGBA,
                glow::UNSIGNED_BYTE,
                Some(atlas_img.as_raw()),
            );

            if level < max_level {
                current_tiles = current_tiles
                    .into_iter()
                    .map(|img| downsample_box_2x2(&img))
                    .collect();
            }
        }

        gl.bind_texture(glow::TEXTURE_2D, None);
        Ok(TextureAtlas { texture, uvs })
    }
}

fn downsample_box_2x2(src: &RgbaImage) -> RgbaImage {
    let nw = (src.width() / 2).max(1);
    let nh = (src.height() / 2).max(1);
    let mut dst: RgbaImage = ImageBuffer::new(nw, nh);

    for y in 0..nh {
        for x in 0..nw {
            let p00 = src.get_pixel(x * 2, y * 2).0;
            let p10 = src.get_pixel((x * 2 + 1).min(src.width() - 1), y * 2).0;
            let p01 = src.get_pixel(x * 2, (y * 2 + 1).min(src.height() - 1)).0;
            let p11 = src
                .get_pixel(
                    (x * 2 + 1).min(src.width() - 1),
                    (y * 2 + 1).min(src.height() - 1),
                )
                .0;

            let mut avg = [0u8; 4];
            for c in 0..4 {
                avg[c] =
                    ((p00[c] as u32 + p10[c] as u32 + p01[c] as u32 + p11[c] as u32) / 4) as u8;
            }
            dst.put_pixel(x, y, Rgba(avg));
        }
    }
    dst
}
