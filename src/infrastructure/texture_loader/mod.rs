mod bitmap_font;
mod block_atlas;
mod block_fallbacks;
mod entity_atlas;
mod entity_fallbacks;
mod item_fallbacks;
mod ui_atlas;
mod ui_fallbacks;

pub use bitmap_font::load_bitmap_font;
pub use block_atlas::{AtlasBuilder, TextureAtlas};
pub use entity_atlas::{EntitySkinKey, EntityTextureAtlas, PlayerSkinSpec};
pub use ui_atlas::UiAtlas;

use glow::HasContext;
use image::RgbaImage;

pub(crate) const TILE_SIZE: u32 = 16;
pub(crate) const ATLAS_GRID: u32 = 16; // 16x16 tiles = 256 slots (blocos + itens)

/// Faz upload de uma `RgbaImage` para uma textura OpenGL 2D com filtragem NEAREST e CLAMP_TO_EDGE.
pub(crate) unsafe fn upload_rgba_texture_nearest(
    gl: &glow::Context,
    img: &RgbaImage,
) -> Result<glow::Texture, String> {
    let tex = gl.create_texture()?;
    gl.bind_texture(glow::TEXTURE_2D, Some(tex));
    gl.tex_parameter_i32(
        glow::TEXTURE_2D,
        glow::TEXTURE_MIN_FILTER,
        glow::NEAREST as i32,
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

    gl.tex_image_2d(
        glow::TEXTURE_2D,
        0,
        glow::RGBA as i32,
        img.width() as i32,
        img.height() as i32,
        0,
        glow::RGBA,
        glow::UNSIGNED_BYTE,
        Some(img.as_raw()),
    );
    gl.bind_texture(glow::TEXTURE_2D, None);
    Ok(tex)
}
