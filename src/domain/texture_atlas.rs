use crate::components::mobs::MobKind;

use super::block::BlockId;
use super::inventory::ItemId;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum BlockFace {
    Top,
    Bottom,
    North,
    South,
    West,
    East,
}

#[derive(Debug, Clone, Copy, Default)]
pub struct UvRect {
    pub u_min: f32,
    pub v_min: f32,
    pub u_max: f32,
    pub v_max: f32,
}

/// Coordenadas UV independentes para as 6 faces de uma caixa (usado em modelos de entidades/mobs).
#[derive(Debug, Clone, Copy, Default)]
pub struct BoxUvRects {
    pub top: UvRect,
    pub bottom: UvRect,
    pub north: UvRect, // Front (-Z)
    pub south: UvRect, // Back (+Z)
    pub west: UvRect,  // Right (-X)
    pub east: UvRect,  // Left (+X)
}

impl BoxUvRects {
    #[inline]
    pub const fn uniform(rect: UvRect) -> Self {
        Self {
            top: rect,
            bottom: rect,
            north: rect,
            south: rect,
            west: rect,
            east: rect,
        }
    }

    #[inline]
    pub const fn as_array(self) -> [UvRect; 6] {
        [
            self.top,
            self.bottom,
            self.north,
            self.south,
            self.west,
            self.east,
        ]
    }
}

/// Calcula as 6 regiões UV seguindo o layout padrão de Box-UV unwrap do Minecraft:
/// A partir da origem `(tex_x, tex_y)` em pixels na skin `(tex_w, tex_h)` para uma caixa `(w, h, d)`:
/// - Top:    `(tex_x + d,         tex_y)`     tamanho `(w, d)`
/// - Bottom: `(tex_x + d + w,     tex_y)`     tamanho `(w, d)`
/// - West:   `(tex_x,             tex_y + d)` tamanho `(d, h)`
/// - North:  `(tex_x + d,         tex_y + d)` tamanho `(w, h)`
/// - East:   `(tex_x + d + w,     tex_y + d)` tamanho `(d, h)`
/// - South:  `(tex_x + d + w + d, tex_y + d)` tamanho `(w, h)`
#[inline]
pub fn compute_minecraft_box_uvs(
    tex_x: u32,
    tex_y: u32,
    w: u32,
    h: u32,
    d: u32,
    tex_w: u32,
    tex_h: u32,
) -> BoxUvRects {
    let pixel_rect = |px: u32, py: u32, pw: u32, ph: u32| -> UvRect {
        UvRect {
            u_min: px as f32 / tex_w as f32,
            v_min: py as f32 / tex_h as f32,
            u_max: (px + pw) as f32 / tex_w as f32,
            v_max: (py + ph) as f32 / tex_h as f32,
        }
    };

    BoxUvRects {
        top: pixel_rect(tex_x + d, tex_y, w, d),
        bottom: pixel_rect(tex_x + d + w, tex_y, w, d),
        west: pixel_rect(tex_x, tex_y + d, d, h),
        north: pixel_rect(tex_x + d, tex_y + d, w, h),
        east: pixel_rect(tex_x + d + w, tex_y + d, d, h),
        south: pixel_rect(tex_x + d + w + d, tex_y + d, w, h),
    }
}

/// Contrato (Port) para consulta de coordenadas UV de blocos no Texture Atlas.
pub trait TextureUvProvider {
    fn get_uv(&self, block: BlockId, face: BlockFace) -> UvRect;

    /// Retorna uma segunda camada de textura (overlay colorido por bioma) para a face, se houver.
    fn get_face_overlay_uv(&self, _block: BlockId, _face: BlockFace) -> Option<UvRect> {
        None
    }
}

/// Contrato (Port) para consulta de coordenadas UV de itens no Texture Atlas.
pub trait ItemUvProvider {
    fn get_item_uv(&self, item: ItemId) -> Option<UvRect>;
}

/// Contrato (Port) para consulta de dimensões e Box-UVs das skins de entidades.
pub trait EntityTextureProvider {
    fn skin_dimensions(&self, kind: MobKind) -> (u32, u32);
    fn fur_dimensions(&self, kind: MobKind) -> Option<(u32, u32)>;
}
