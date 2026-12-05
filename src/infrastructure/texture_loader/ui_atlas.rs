use std::collections::HashMap;
use std::fs;
use std::path::Path;

use image::{ImageBuffer, Rgba, RgbaImage};

use super::ui_fallbacks::generate_ui_fallback_tile;
use super::{upload_rgba_texture_nearest, TILE_SIZE};
use crate::domain::texture_atlas::UvRect;

/// Atlas dedicado para ícones de HUD (corações, pernis de fome) e itens (maçã, carne)
pub struct UiAtlas {
    pub texture: glow::Texture,
    uvs: HashMap<String, UvRect>,
}

impl UiAtlas {
    pub unsafe fn load(gl: &glow::Context, ui_dir: &Path) -> Result<Self, String> {
        let _ = fs::create_dir_all(ui_dir);
        let names = [
            "heart_full",
            "heart_half",
            "heart_empty",
            "hunger_full",
            "hunger_half",
            "hunger_empty",
            "apple",
            "cooked_beef",
        ];

        // Grade 4x4 de tiles 16x16 = 64x64 px
        let grid = 4u32;
        let atlas_sz = grid * TILE_SIZE;
        let mut atlas_img: RgbaImage =
            ImageBuffer::from_pixel(atlas_sz, atlas_sz, Rgba([0, 0, 0, 0]));
        let mut uvs = HashMap::new();
        let inv_grid = 1.0 / grid as f32;
        let eps = 0.001;

        for (idx, name) in names.iter().enumerate() {
            let path = ui_dir.join(format!("{}.png", name));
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
                    .unwrap_or_else(|_| generate_ui_fallback_tile(name))
            } else {
                let fallback = generate_ui_fallback_tile(name);
                let _ = fallback.save(&path);
                fallback
            };

            let gx = (idx as u32) % grid;
            let gy = (idx as u32) / grid;
            image::imageops::replace(
                &mut atlas_img,
                &img,
                (gx * TILE_SIZE) as i64,
                (gy * TILE_SIZE) as i64,
            );

            uvs.insert(
                name.to_string(),
                UvRect {
                    u_min: gx as f32 * inv_grid + eps,
                    v_min: gy as f32 * inv_grid + eps,
                    u_max: (gx + 1) as f32 * inv_grid - eps,
                    v_max: (gy + 1) as f32 * inv_grid - eps,
                },
            );
        }

        let texture = upload_rgba_texture_nearest(gl, &atlas_img)?;
        Ok(Self { texture, uvs })
    }

    #[inline]
    pub fn get(&self, name: &str) -> UvRect {
        self.uvs.get(name).copied().unwrap_or_default()
    }
}
