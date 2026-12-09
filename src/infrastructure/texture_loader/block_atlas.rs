use std::collections::HashMap;
use std::fs;
use std::path::Path;

use glow::HasContext;
use image::{ImageBuffer, Rgba, RgbaImage};

use super::block_fallbacks::generate_fallback_tile;
use super::ui_fallbacks::generate_ui_fallback_tile;
use super::{ATLAS_GRID, TILE_SIZE};
use crate::domain::block::BlockId;
use crate::domain::inventory::{FoodType, ItemId};
use crate::domain::texture_atlas::{BlockFace, ItemUvProvider, TextureUvProvider, UvRect};

pub struct TextureAtlas {
    pub texture: glow::Texture,
    pub tile_size: u32,
    uvs: HashMap<(BlockId, BlockFace), UvRect>,
    overlay_uvs: HashMap<(BlockId, BlockFace), UvRect>,
    item_uvs: HashMap<ItemId, UvRect>,
    tile_images: HashMap<String, RgbaImage>,
}

impl TextureAtlas {
    /// Retorna a imagem RGBA original de um tile registrado (útil para gerar malhas 3D extrudadas de itens).
    #[inline]
    pub fn tile_image(&self, name: &str) -> Option<&RgbaImage> {
        self.tile_images.get(name)
    }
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

    #[inline]
    fn get_face_overlay_uv(&self, block: BlockId, face: BlockFace) -> Option<UvRect> {
        self.overlay_uvs.get(&(block, face)).copied()
    }
}

impl ItemUvProvider for TextureAtlas {
    #[inline]
    fn get_item_uv(&self, item: ItemId) -> Option<UvRect> {
        match item {
            ItemId::Block(block) => Some(self.get_uv(block, BlockFace::South)),
            ItemId::Food(_) => self.item_uvs.get(&item).copied(),
        }
    }
}

pub struct AtlasBuilder {
    tile_size: u32,
    tiles: Vec<(String, RgbaImage)>,
    tile_indices: HashMap<String, u32>,
    mappings: HashMap<(BlockId, BlockFace), String>,
    overlay_mappings: HashMap<(BlockId, BlockFace), String>,
    item_mappings: HashMap<ItemId, String>,
}

impl AtlasBuilder {
    pub fn new() -> Self {
        Self {
            tile_size: TILE_SIZE,
            tiles: Vec::new(),
            tile_indices: HashMap::new(),
            mappings: HashMap::new(),
            overlay_mappings: HashMap::new(),
            item_mappings: HashMap::new(),
        }
    }

    /// Detecta automaticamente a resolução base de resource pack (16x16, 32x32, 64x64...)
    /// a partir da primeira textura válida encontrada em `base_dir`.
    pub fn detect_pack_resolution(&mut self, base_dir: &Path) {
        let Ok(entries) = fs::read_dir(base_dir) else {
            return;
        };
        for entry in entries.flatten() {
            let path = entry.path();
            if path.extension().and_then(|e| e.to_str()) == Some("png") {
                if let Ok(dims) = image::image_dimensions(&path) {
                    if dims.0 >= 16 && dims.0 == dims.1 && dims.0.is_power_of_two() {
                        self.tile_size = dims.0;
                        break;
                    }
                }
            }
        }
    }

    /// Registra uma textura de bloco em `assets/textures/blocks/<name>.png` (ou cria fallback procedural)
    pub fn register_tile(&mut self, name: &str, base_dir: &Path) {
        if self.tile_indices.contains_key(name) {
            return;
        }
        let path = base_dir.join(format!("{}.png", name));
        let img = if path.exists() {
            image::open(&path)
                .map(|i| {
                    let rgba = i.to_rgba8();
                    if rgba.width() == self.tile_size && rgba.height() == self.tile_size {
                        rgba
                    } else {
                        image::imageops::resize(
                            &rgba,
                            self.tile_size,
                            self.tile_size,
                            image::imageops::FilterType::Nearest,
                        )
                    }
                })
                .unwrap_or_else(|_| self.scaled_block_fallback(name))
        } else {
            let fallback = self.scaled_block_fallback(name);
            let _ = fs::create_dir_all(base_dir);
            let _ = fallback.save(&path);
            fallback
        };

        self.insert_tile(name, img);
    }

    /// Registra um sprite de item em `assets/textures/items/<name>.png`.
    /// Se ainda existir apenas no diretório legado `ui/`, migra automaticamente para `items/`.
    /// Registra a textura de um item 2D (`assets/textures/items/<name>.png`) preservando sua resolução nativa.
    /// Registra a textura de um item 2D (`assets/textures/items/<name>.png`) preservando sua resolução nativa.
    /// Registra a textura de um item 2D (`assets/textures/items/<name>.png`) preservando sua resolução nativa.
    pub fn register_item_tile(&mut self, name: &str, items_dir: &Path) {
        if self.tile_indices.contains_key(name) {
            return;
        }
        let _ = fs::create_dir_all(items_dir);
        let item_path = items_dir.join(format!("{}.png", name));
        let img = if item_path.exists() {
            image::open(&item_path)
                .map(|i| i.to_rgba8())
                .unwrap_or_else(|_| super::item_fallbacks::generate_item_fallback_tile(name))
        } else {
            let fallback = super::item_fallbacks::generate_item_fallback_tile(name);
            let _ = fallback.save(&item_path);
            fallback
        };
        let idx = self.tiles.len() as u32;
        self.tiles.push((name.to_string(), img));
        self.tile_indices.insert(name.to_string(), idx);
    }

    fn normalize_tile_image(&self, rgba: RgbaImage) -> RgbaImage {
        if rgba.width() == self.tile_size && rgba.height() == self.tile_size {
            rgba
        } else {
            image::imageops::resize(
                &rgba,
                self.tile_size,
                self.tile_size,
                image::imageops::FilterType::Nearest,
            )
        }
    }

    fn scaled_block_fallback(&self, name: &str) -> RgbaImage {
        let base = generate_fallback_tile(name);
        self.normalize_tile_image(base)
    }

    fn scaled_item_fallback(&self, name: &str) -> RgbaImage {
        let base = generate_ui_fallback_tile(name);
        self.normalize_tile_image(base)
    }

    fn insert_tile(&mut self, name: &str, img: RgbaImage) {
        let idx = self.tiles.len() as u32;
        assert!(
            idx < ATLAS_GRID * ATLAS_GRID,
            "Capacidade máxima do TextureAtlas ({}) excedida ao registrar '{}'",
            ATLAS_GRID * ATLAS_GRID,
            name
        );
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

    pub fn map_face_overlay(&mut self, block: BlockId, face: BlockFace, tile_name: &str) {
        self.overlay_mappings
            .insert((block, face), tile_name.to_string());
    }

    pub fn map_food_item(&mut self, food: FoodType, tile_name: &str) {
        self.item_mappings
            .insert(ItemId::Food(food), tile_name.to_string());
    }

    /// Constrói o Texture Atlas com mipmaps manuais por tile (evita texture bleeding).
    pub unsafe fn build(self, gl: &glow::Context) -> Result<TextureAtlas, String> {
        let mut uvs = HashMap::new();
        let mut overlay_uvs = HashMap::new();
        let mut item_uvs = HashMap::new();
        let inv_grid = 1.0 / ATLAS_GRID as f32;
        // Inset proporcional ao tamanho do tile evita sangramento de borda em ponto flutuante
        let eps = 0.008 / (ATLAS_GRID as f32 * self.tile_size as f32);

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

        for ((block, face), tile_name) in &self.overlay_mappings {
            if let Some(&idx) = self.tile_indices.get(tile_name) {
                let gx = (idx % ATLAS_GRID) as f32;
                let gy = (idx / ATLAS_GRID) as f32;
                overlay_uvs.insert(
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

        for (item_id, tile_name) in &self.item_mappings {
            if let Some(&idx) = self.tile_indices.get(tile_name) {
                let gx = (idx % ATLAS_GRID) as f32;
                let gy = (idx / ATLAS_GRID) as f32;
                item_uvs.insert(
                    *item_id,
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

        let max_level = self.tile_size.trailing_zeros() as i32;
        gl.tex_parameter_i32(glow::TEXTURE_2D, glow::TEXTURE_MAX_LEVEL, max_level);

        let atlas_base_size = self.tile_size * ATLAS_GRID;
        let mut tile_images = HashMap::with_capacity(self.tiles.len());
        let mut current_tiles: Vec<RgbaImage> = Vec::with_capacity(self.tiles.len());

        for (name, img) in self.tiles {
            tile_images.insert(name, img.clone());
            current_tiles.push(img);
        }

        for level in 0..=max_level {
            let tile_dim = self.tile_size >> level;
            let atlas_dim = atlas_base_size >> level;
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
        Ok(TextureAtlas {
            texture,
            tile_size: self.tile_size,
            uvs,
            overlay_uvs,
            item_uvs,
            tile_images,
        })
    }
}

fn downsample_box_2x2(src: &RgbaImage) -> RgbaImage {
    let nw = (src.width() / 2).max(1);
    let nh = (src.height() / 2).max(1);
    let mut dst: RgbaImage = ImageBuffer::new(nw, nh);

    for y in 0..nh {
        for x in 0..nw {
            let samples = [
                src.get_pixel(x * 2, y * 2).0,
                src.get_pixel((x * 2 + 1).min(src.width() - 1), y * 2).0,
                src.get_pixel(x * 2, (y * 2 + 1).min(src.height() - 1)).0,
                src.get_pixel(
                    (x * 2 + 1).min(src.width() - 1),
                    (y * 2 + 1).min(src.height() - 1),
                )
                .0,
            ];

            let mut sum_a = 0u32;
            let mut sum_r = 0u32;
            let mut sum_g = 0u32;
            let mut sum_b = 0u32;

            for p in &samples {
                let a = p[3] as u32;
                sum_a += a;
                sum_r += p[0] as u32 * a;
                sum_g += p[1] as u32 * a;
                sum_b += p[2] as u32 * a;
            }

            let avg_a = (sum_a / 4) as u8;
            let avg = if sum_a > 0 {
                [
                    (sum_r / sum_a) as u8,
                    (sum_g / sum_a) as u8,
                    (sum_b / sum_a) as u8,
                    avg_a,
                ]
            } else {
                [0, 0, 0, 0]
            };

            dst.put_pixel(x, y, Rgba(avg));
        }
    }
    dst
}
