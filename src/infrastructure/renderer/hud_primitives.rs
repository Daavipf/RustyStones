use crate::application::game_state::{ActiveUiOverlay, GameState};
use crate::application::launch_config::WorldLaunchConfig;
use crate::domain::block::BlockId;
use crate::domain::crafting::CraftingSession;
use crate::domain::inventory::{Inventory, ItemStack};
use crate::domain::texture_atlas::{BlockFace, ItemUvProvider, TextureUvProvider};
use crate::infrastructure::texture_loader::TextureAtlas;
use crate::infrastructure::ui_menu::{MenuButton, SeedInputFieldState};

#[repr(C)]
#[derive(Debug, Clone, Copy)]
pub struct HudVertex {
    pub pos: [f32; 2],
    pub uv: [f32; 2],
    pub color: [f32; 4],
    pub tex_mode: f32, // 0.0 = cor sólida, 1.0 = atlas blocos, 2.0 = fonte, 3.0 = atlas UI
}

#[derive(Debug, Clone, Default)]
pub struct DebugOverlayInfo {
    /// Linhas alinhadas à esquerda (FPS, XYZ, Bloco, Chunk, Facing, Luz, Tempo)
    pub left_lines: Vec<String>,
    /// Linhas alinhadas à direita (Seed, Entidades, Drops, Status, Bloco Mirado)
    pub right_lines: Vec<String>,
}

/// Dados consolidados de interface e estado passados para o pipeline 2D do `GlRenderer`.
pub struct UiRenderContext<'a> {
    pub game_state: GameState,
    pub inventory: &'a Inventory,
    pub crafting: &'a CraftingSession,
    pub active_overlay: ActiveUiOverlay,
    pub inventory_open: bool,
    pub cursor_pos: (f32, f32),
    pub hud_debug_text: &'a str,
    pub debug_info: Option<&'a DebugOverlayInfo>,
    pub health: f32,
    pub hunger: f32,
    pub eat_progress: Option<f32>,
    pub damage_flash: f32,
    pub launch_config: &'a WorldLaunchConfig,
    pub seed_field_state: &'a SeedInputFieldState,
}

#[inline]
pub fn push_quad(
    verts: &mut Vec<HudVertex>,
    x: f32,
    y: f32,
    w: f32,
    h: f32,
    uv: [f32; 4],
    color: [f32; 4],
    tex_mode: f32,
) {
    let tl = HudVertex {
        pos: [x, y],
        uv: [uv[0], uv[1]],
        color,
        tex_mode,
    };
    let tr = HudVertex {
        pos: [x + w, y],
        uv: [uv[2], uv[1]],
        color,
        tex_mode,
    };
    let br = HudVertex {
        pos: [x + w, y + h],
        uv: [uv[2], uv[3]],
        color,
        tex_mode,
    };
    let bl = HudVertex {
        pos: [x, y + h],
        uv: [uv[0], uv[3]],
        color,
        tex_mode,
    };
    verts.extend_from_slice(&[tl, bl, br, br, tr, tl]);
}

pub fn draw_text(
    verts: &mut Vec<HudVertex>,
    text: &str,
    mut x: f32,
    y: f32,
    scale: f32,
    color: [f32; 4],
) {
    let advance = 8.0 * scale;
    for byte in text.bytes() {
        if (32..127).contains(&byte) {
            let gx = (byte % 16) as f32 / 16.0;
            let gy = (byte / 16) as f32 / 8.0;
            let uv = [gx, gy, gx + 1.0 / 16.0, gy + 1.0 / 8.0];
            push_quad(
                verts,
                x + scale,
                y + scale,
                advance,
                advance,
                uv,
                [0.0, 0.0, 0.0, color[3] * 0.75],
                2.0,
            );
            push_quad(verts, x, y, advance, advance, uv, color, 2.0);
        }
        x += advance;
    }
}

pub fn draw_centered_text(
    verts: &mut Vec<HudVertex>,
    text: &str,
    center_x: f32,
    y: f32,
    scale: f32,
    color: [f32; 4],
) {
    let text_w = text.len() as f32 * 8.0 * scale;
    draw_text(
        verts,
        text,
        (center_x - text_w * 0.5).floor(),
        y.floor(),
        scale,
        color,
    );
}

pub fn draw_menu_button(
    verts: &mut Vec<HudVertex>,
    button: &MenuButton,
    cursor_pos: (f32, f32),
    accent_hover: [f32; 4],
) {
    let hovered = button.contains(cursor_pos.0, cursor_pos.1);
    let r = button.rect;
    let border_color = if hovered {
        [0.95, 0.95, 0.98, 1.0]
    } else {
        [0.45, 0.46, 0.52, 0.92]
    };
    push_quad(
        verts,
        r.x - 2.0,
        r.y - 2.0,
        r.w + 4.0,
        r.h + 4.0,
        [0.0; 4],
        border_color,
        0.0,
    );

    let fill_color = if hovered {
        accent_hover
    } else {
        [0.16, 0.17, 0.21, 0.92]
    };
    push_quad(verts, r.x, r.y, r.w, r.h, [0.0; 4], fill_color, 0.0);
    push_quad(
        verts,
        r.x,
        r.y,
        r.w,
        3.0,
        [0.0; 4],
        [1.0, 1.0, 1.0, if hovered { 0.25 } else { 0.10 }],
        0.0,
    );

    let scale = 2.0;
    let (cx, cy) = r.center();
    let text_color = if hovered {
        [1.0, 0.98, 0.72, 1.0]
    } else {
        [0.95, 0.95, 0.97, 1.0]
    };
    draw_centered_text(verts, button.label, cx, cy - 4.0 * scale, scale, text_color);
}

pub fn draw_stack_in_slot(
    verts: &mut Vec<HudVertex>,
    atlas: &TextureAtlas,
    sx: f32,
    sy: f32,
    size: f32,
    stack: ItemStack,
) {
    let pad = (size * 0.17).floor();
    let iw = size - pad * 2.0;
    if let Some(block) = stack.item.as_block() {
        if block != BlockId::Air {
            let uv = atlas.get_uv(block, BlockFace::South);
            let item_tint = match block {
                BlockId::Leaves => [0.46, 0.74, 0.25, 1.0],
                _ => [1.0; 4],
            };
            push_quad(
                verts,
                sx + pad,
                sy + pad,
                iw,
                iw,
                [uv.u_min, uv.v_min, uv.u_max, uv.v_max],
                item_tint,
                1.0,
            );
            if let Some(ov_uv) = atlas.get_face_overlay_uv(block, BlockFace::South) {
                push_quad(
                    verts,
                    sx + pad,
                    sy + pad,
                    iw,
                    iw,
                    [ov_uv.u_min, ov_uv.v_min, ov_uv.u_max, ov_uv.v_max],
                    [0.56, 0.84, 0.34, 1.0],
                    1.0,
                );
            }
        }
    } else if let Some(uv) = atlas.get_item_uv(stack.item) {
        push_quad(
            verts,
            sx + pad,
            sy + pad,
            iw,
            iw,
            [uv.u_min, uv.v_min, uv.u_max, uv.v_max],
            [1.0; 4],
            1.0,
        );
    }

    if stack.count > 1 {
        let count_str = format!("{}", stack.count);
        let scale = 1.6;
        let text_w = count_str.len() as f32 * 8.0 * scale;
        draw_text(
            verts,
            &count_str,
            sx + size - text_w - 3.0,
            sy + size - 8.0 * scale - 2.0,
            scale,
            [1.0; 4],
        );
    }
}
