use std::collections::HashMap;
use std::fs;
use std::path::Path;

use image::{ImageBuffer, Rgba, RgbaImage};

use super::ui_fallbacks::generate_ui_fallback_tile;
use super::{upload_rgba_texture_nearest, TILE_SIZE};
use crate::domain::texture_atlas::UvRect;

/// Atlas dedicado exclusivamente para ícones de HUD (corações de vida e pernis de fome).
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
        ];

        // Grade 3x2 de tiles 16x16 = 48x32 px
        let grid_w = 3u32;
        let grid_h = 2u32;
        let mut atlas_img: RgbaImage =
            ImageBuffer::from_pixel(grid_w * TILE_SIZE, grid_h * TILE_SIZE, Rgba([0, 0, 0, 0]));
        let mut uvs = HashMap::new();
        let inv_gw = 1.0 / grid_w as f32;
        let inv_gh = 1.0 / grid_h as f32;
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

            let gx = (idx as u32) % grid_w;
            let gy = (idx as u32) / grid_w;
            image::imageops::replace(
                &mut atlas_img,
                &img,
                (gx * TILE_SIZE) as i64,
                (gy * TILE_SIZE) as i64,
            );

            uvs.insert(
                name.to_string(),
                UvRect {
                    u_min: gx as f32 * inv_gw + eps,
                    v_min: gy as f32 * inv_gh + eps,
                    u_max: (gx + 1) as f32 * inv_gw - eps,
                    v_max: (gy + 1) as f32 * inv_gh - eps,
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
