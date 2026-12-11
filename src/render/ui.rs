use std::mem::size_of;

use crate::components::{Health, Hunger};
use crate::items::{CraftingMode, ItemStack, PlayerInventory, HOTBAR_SIZE};
use crate::render::BitmapTextRenderer;
use crate::systems::game_state::GameMode;

use super::shader::ShaderProgram;

const UI_VERT: &str = r#"
#version 330 core
layout (location = 0) in vec2 aPos;
layout (location = 1) in vec4 aColor;

out vec4 vColor;
uniform vec2 uScreenSize;

void main() {
    vec2 ndc = vec2(
        (aPos.x / uScreenSize.x) * 2.0 - 1.0,
        1.0 - (aPos.y / uScreenSize.y) * 2.0
    );
    vColor = aColor;
    gl_Position = vec4(ndc, 0.0, 1.0);
}
"#;

const UI_FRAG: &str = r#"
#version 330 core
in vec4 vColor;
out vec4 FragColor;

void main() {
    FragColor = vColor;
}
"#;

const MAX_UI_QUADS: usize = 1024;
pub const SLOT_SIZE: f32 = 44.0;
pub const SLOT_GAP: f32 = 6.0;

#[repr(C)]
#[derive(Copy, Clone)]
struct RectVertex {
    pos: [f32; 2],
    color: [f32; 4],
}

#[derive(Copy, Clone, Debug)]
pub enum UiSlotTarget {
    Inventory(usize), // 0..36
    CraftGrid(usize), // 0..9 (row * 3 + col)
    CraftOutput,
}

#[derive(Copy, Clone, Debug)]
pub struct UiSlotRect {
    pub x: f32,
    pub y: f32,
    pub size: f32,
    pub target: UiSlotTarget,
}

impl UiSlotRect {
    #[inline]
    pub fn contains(&self, px: f32, py: f32) -> bool {
        px >= self.x && px <= self.x + self.size && py >= self.y && py <= self.y + self.size
    }
}

pub struct UiLayout {
    pub panel_rect: Option<[f32; 4]>, // [x, y, w, h]
    pub slots: Vec<UiSlotRect>,
}

#[derive(Copy, Clone, Eq, PartialEq, Debug)]
pub enum MenuAction {
    CreateWorld,
    Resume,
    Respawn,
    ReturnToMenu,
    Quit,
}

#[derive(Copy, Clone, Debug)]
pub struct MenuButtonRect {
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
    pub label: &'static str,
    pub action: MenuAction,
}

impl MenuButtonRect {
    #[inline]
    pub fn contains(&self, px: f32, py: f32) -> bool {
        px >= self.x && px <= self.x + self.w && py >= self.y && py <= self.y + self.h
    }
}

pub fn compute_menu_buttons(screen_w: f32, screen_h: f32, mode: GameMode) -> Vec<MenuButtonRect> {
    let btn_w = 320.0;
    let btn_h = 46.0;
    let bx = (screen_w - btn_w) * 0.5;
    let cy = screen_h * 0.5;

    match mode {
        GameMode::MainMenu => vec![
            MenuButtonRect {
                x: bx,
                y: cy + 28.0,
                w: btn_w,
                h: btn_h,
                label: "CRIAR MUNDO",
                action: MenuAction::CreateWorld,
            },
            MenuButtonRect {
                x: bx,
                y: cy + 88.0,
                w: btn_w,
                h: btn_h,
                label: "SAIR DO JOGO",
                action: MenuAction::Quit,
            },
        ],
        GameMode::Paused => vec![
            MenuButtonRect {
                x: bx,
                y: cy - 10.0,
                w: btn_w,
                h: btn_h,
                label: "CONTINUAR",
                action: MenuAction::Resume,
            },
            MenuButtonRect {
                x: bx,
                y: cy + 50.0,
                w: btn_w,
                h: btn_h,
                label: "VOLTAR AO MENU",
                action: MenuAction::ReturnToMenu,
            },
        ],
        GameMode::GameOver => vec![
            MenuButtonRect {
                x: bx,
                y: cy - 10.0,
                w: btn_w,
                h: btn_h,
                label: "RENASCER",
                action: MenuAction::Respawn,
            },
            MenuButtonRect {
                x: bx,
                y: cy + 50.0,
                w: btn_w,
                h: btn_h,
                label: "VOLTAR AO MENU",
                action: MenuAction::ReturnToMenu,
            },
        ],
        GameMode::Playing => Vec::new(),
    }
}

/// Calcula o layout determinístico da HUD e das janelas de inventário/crafting table.
pub fn compute_ui_layout(screen_w: f32, screen_h: f32, mode: CraftingMode) -> UiLayout {
    let mut slots = Vec::with_capacity(48);

    // 1. Hotbar inferior sempre visível (slots 0..9)
    let hotbar_w = HOTBAR_SIZE as f32 * SLOT_SIZE + (HOTBAR_SIZE - 1) as f32 * SLOT_GAP;
    let hotbar_x = (screen_w - hotbar_w) * 0.5;
    let hotbar_y = screen_h - SLOT_SIZE - 14.0;

    if !mode.is_open() {
        for i in 0..HOTBAR_SIZE {
            slots.push(UiSlotRect {
                x: hotbar_x + i as f32 * (SLOT_SIZE + SLOT_GAP),
                y: hotbar_y,
                size: SLOT_SIZE,
                target: UiSlotTarget::Inventory(i),
            });
        }
        return UiLayout {
            panel_rect: None,
            slots,
        };
    }

    // 2. Painel modal centralizado (Inventário 2x2 ou Crafting Table 3x3)
    let panel_w = 9.0 * SLOT_SIZE + 8.0 * SLOT_GAP + 36.0;
    let panel_h = 330.0;
    let px = (screen_w - panel_w) * 0.5;
    let py = (screen_h - panel_h) * 0.5;

    let dim = mode.grid_dim();
    let craft_x = px + 36.0;
    let craft_y = py + 34.0;

    for r in 0..dim {
        for c in 0..dim {
            slots.push(UiSlotRect {
                x: craft_x + c as f32 * (SLOT_SIZE + SLOT_GAP),
                y: craft_y + r as f32 * (SLOT_SIZE + SLOT_GAP),
                size: SLOT_SIZE,
                target: UiSlotTarget::CraftGrid(r * 3 + c),
            });
        }
    }

    // Slot de resultado de crafting à direita da grade
    let out_x = craft_x + 3.0 * (SLOT_SIZE + SLOT_GAP) + 56.0;
    let out_y = craft_y + (dim as f32 - 1.0) * 0.5 * (SLOT_SIZE + SLOT_GAP);
    slots.push(UiSlotRect {
        x: out_x,
        y: out_y,
        size: SLOT_SIZE,
        target: UiSlotTarget::CraftOutput,
    });

    // Mochila 3x9 (slots 9..36)
    let inv_x = px + 18.0;
    let inv_y = py + 150.0;
    for row in 0..3 {
        for col in 0..9 {
            let idx = HOTBAR_SIZE + row * 9 + col;
            slots.push(UiSlotRect {
                x: inv_x + col as f32 * (SLOT_SIZE + SLOT_GAP),
                y: inv_y + row as f32 * (SLOT_SIZE + SLOT_GAP),
                size: SLOT_SIZE,
                target: UiSlotTarget::Inventory(idx),
            });
        }
    }

    // Hotbar integrada na base do painel (slots 0..9)
    let panel_hotbar_y = inv_y + 3.0 * (SLOT_SIZE + SLOT_GAP) + 12.0;
    for i in 0..HOTBAR_SIZE {
        slots.push(UiSlotRect {
            x: inv_x + i as f32 * (SLOT_SIZE + SLOT_GAP),
            y: panel_hotbar_y,
            size: SLOT_SIZE,
            target: UiSlotTarget::Inventory(i),
        });
    }

    UiLayout {
        panel_rect: Some([px, py, panel_w, panel_h]),
        slots,
    }
}

pub struct UiRenderer {
    shader: ShaderProgram,
    vao: u32,
    vbo: u32,
    ebo: u32,
}

impl UiRenderer {
    pub fn new() -> Self {
        let shader = ShaderProgram::new(UI_VERT, UI_FRAG);

        let mut indices = Vec::with_capacity(MAX_UI_QUADS * 6);
        for q in 0..MAX_UI_QUADS as u32 {
            let b = q * 4;
            indices.extend_from_slice(&[b, b + 1, b + 2, b + 2, b + 3, b]);
        }

        let mut vao = 0;
        let mut vbo = 0;
        let mut ebo = 0;
        unsafe {
            gl::GenVertexArrays(1, &mut vao);
            gl::GenBuffers(1, &mut vbo);
            gl::GenBuffers(1, &mut ebo);

            gl::BindVertexArray(vao);
            gl::BindBuffer(gl::ARRAY_BUFFER, vbo);
            gl::BufferData(
                gl::ARRAY_BUFFER,
                (MAX_UI_QUADS * 4 * size_of::<RectVertex>()) as isize,
                std::ptr::null(),
                gl::DYNAMIC_DRAW,
            );

            gl::BindBuffer(gl::ELEMENT_ARRAY_BUFFER, ebo);
            gl::BufferData(
                gl::ELEMENT_ARRAY_BUFFER,
                (indices.len() * size_of::<u32>()) as isize,
                indices.as_ptr() as *const _,
                gl::STATIC_DRAW,
            );

            let stride = size_of::<RectVertex>() as i32;
            gl::EnableVertexAttribArray(0);
            gl::VertexAttribPointer(0, 2, gl::FLOAT, gl::FALSE, stride, std::ptr::null());

            gl::EnableVertexAttribArray(1);
            gl::VertexAttribPointer(
                1,
                4,
                gl::FLOAT,
                gl::FALSE,
                stride,
                (2 * size_of::<f32>()) as *const _,
            );

            gl::BindVertexArray(0);
        }

        Self {
            shader,
            vao,
            vbo,
            ebo,
        }
    }

    pub fn draw_inventory_ui(
        &self,
        text: &BitmapTextRenderer,
        screen_w: f32,
        screen_h: f32,
        cursor_pos: (f32, f32),
        inv: &PlayerInventory,
        health: Option<Health>,
        hunger: Option<Hunger>,
    ) {
        let layout = compute_ui_layout(screen_w, screen_h, inv.mode);
        let mut verts = Vec::with_capacity(MAX_UI_QUADS * 4);
        let mut labels: Vec<(f32, f32, f32, String)> = Vec::new();

        // Barras de Vida (esquerda) e Fome (direita) logo acima da hotbar quando em jogo
        if !inv.mode.is_open() {
            let hotbar_w = HOTBAR_SIZE as f32 * SLOT_SIZE + (HOTBAR_SIZE - 1) as f32 * SLOT_GAP;
            let hotbar_x = (screen_w - hotbar_w) * 0.5;
            let bars_y = screen_h - SLOT_SIZE - 34.0;

            if let Some(hp) = health {
                Self::push_segmented_bar(
                    &mut verts,
                    hotbar_x,
                    bars_y,
                    10,
                    hp.current,
                    hp.max,
                    [0.88, 0.16, 0.20, 1.0],
                    [0.22, 0.06, 0.08, 0.85],
                );
            }
            if let Some(hg) = hunger {
                let icon_w = 14.0;
                let icon_gap = 3.0;
                let total_w = 10.0 * icon_w + 9.0 * icon_gap;
                Self::push_segmented_bar(
                    &mut verts,
                    hotbar_x + hotbar_w - total_w,
                    bars_y,
                    10,
                    hg.food,
                    hg.max_food,
                    [0.78, 0.48, 0.18, 1.0],
                    [0.20, 0.12, 0.05, 0.85],
                );
            }
        }

        // Fundo escurecido e janela modal quando aberto
        if let Some([px, py, pw, ph]) = layout.panel_rect {
            Self::push_rect(
                &mut verts,
                0.0,
                0.0,
                screen_w,
                screen_h,
                [0.0, 0.0, 0.0, 0.45],
            );
            Self::push_bordered_box(
                &mut verts,
                px,
                py,
                pw,
                ph,
                [0.14, 0.15, 0.18, 0.96],
                [0.45, 0.48, 0.54, 1.0],
                2.0,
            );

            let title = match inv.mode {
                CraftingMode::Inventory2x2 => "INVENTORY & CRAFTING (2x2)",
                CraftingMode::CraftingTable3x3 => "CRAFTING TABLE (3x3)",
                CraftingMode::Closed => "",
            };
            labels.push((px + 18.0, py + 12.0, 1.5, title.to_string()));

            let dim = inv.mode.grid_dim();
            let arrow_x = px + 36.0 + 3.0 * (SLOT_SIZE + SLOT_GAP) + 18.0;
            let arrow_y = py + 34.0 + (dim as f32 - 1.0) * 0.5 * (SLOT_SIZE + SLOT_GAP) + 14.0;
            labels.push((arrow_x, arrow_y, 2.0, "=>".to_string()));
        }

        // Desenha todos os slots e seus itens
        for slot_rect in &layout.slots {
            let hovered = inv.mode.is_open() && slot_rect.contains(cursor_pos.0, cursor_pos.1);
            let is_selected_hotbar = matches!(
                slot_rect.target,
                UiSlotTarget::Inventory(idx) if idx == inv.selected_hotbar
            );

            let border = if is_selected_hotbar {
                [0.98, 0.85, 0.25, 1.0]
            } else if hovered {
                [0.85, 0.90, 1.0, 1.0]
            } else {
                [0.34, 0.37, 0.42, 1.0]
            };

            let fill = if hovered {
                [0.24, 0.27, 0.33, 0.92]
            } else {
                [0.10, 0.11, 0.13, 0.88]
            };

            Self::push_bordered_box(
                &mut verts,
                slot_rect.x,
                slot_rect.y,
                slot_rect.size,
                slot_rect.size,
                fill,
                border,
                if is_selected_hotbar { 3.0 } else { 2.0 },
            );

            let stack = match slot_rect.target {
                UiSlotTarget::Inventory(i) => inv.slots[i],
                UiSlotTarget::CraftGrid(i) => inv.craft_grid[i],
                UiSlotTarget::CraftOutput => inv.craft_output,
            };

            if let Some(st) = stack {
                Self::push_item_icon(&mut verts, &mut labels, slot_rect.x, slot_rect.y, st);
            }
        }

        // Item preso no cursor do mouse
        if inv.mode.is_open() {
            if let Some(cursor_stack) = inv.cursor {
                Self::push_item_icon(
                    &mut verts,
                    &mut labels,
                    cursor_pos.0 - SLOT_SIZE * 0.5,
                    cursor_pos.1 - SLOT_SIZE * 0.5,
                    cursor_stack,
                );
            }
        }

        self.flush_quads(screen_w, screen_h, &verts);

        for (lx, ly, scale, txt) in labels {
            text.draw_lines(screen_w, screen_h, lx, ly, scale, &[txt]);
        }
    }

    pub fn draw_state_overlay(
        &self,
        text: &BitmapTextRenderer,
        screen_w: f32,
        screen_h: f32,
        cursor_pos: (f32, f32),
        mode: GameMode,
        seed_input: &str,
    ) {
        let mut verts = Vec::with_capacity(256);
        let mut labels: Vec<(f32, f32, f32, String)> = Vec::new();

        let backdrop = match mode {
            GameMode::MainMenu => [0.02, 0.03, 0.05, 0.35],
            GameMode::Paused => [0.02, 0.03, 0.05, 0.58],
            GameMode::GameOver => [0.35, 0.02, 0.02, 0.62],
            GameMode::Playing => return,
        };
        Self::push_rect(&mut verts, 0.0, 0.0, screen_w, screen_h, backdrop);

        let title = match mode {
            GameMode::MainMenu => "RUSTY STONES",
            GameMode::Paused => "JOGO PAUSADO",
            GameMode::GameOver => "VOCE MORREU!",
            GameMode::Playing => "",
        };
        let title_scale = if mode == GameMode::MainMenu { 4.0 } else { 3.0 };
        let title_w = title.chars().count() as f32 * 8.0 * title_scale;
        labels.push((
            (screen_w - title_w) * 0.5,
            screen_h * 0.5 - 140.0,
            title_scale,
            title.to_string(),
        ));

        if mode == GameMode::MainMenu {
            let box_w = 320.0;
            let box_h = 40.0;
            let bx = (screen_w - box_w) * 0.5;
            let by = screen_h * 0.5 - 42.0;

            labels.push((bx, by - 22.0, 1.5, "SEED DO MUNDO:".to_string()));
            Self::push_bordered_box(
                &mut verts,
                bx,
                by,
                box_w,
                box_h,
                [0.08, 0.09, 0.12, 0.92],
                [0.65, 0.72, 0.82, 1.0],
                2.0,
            );
            let display_seed = format!("{}_", seed_input);
            labels.push((bx + 12.0, by + 12.0, 2.0, display_seed));
        }

        let buttons = compute_menu_buttons(screen_w, screen_h, mode);
        for btn in &buttons {
            let hovered = btn.contains(cursor_pos.0, cursor_pos.1);
            let fill = if hovered {
                [0.24, 0.30, 0.40, 0.95]
            } else {
                [0.14, 0.16, 0.20, 0.92]
            };
            let border = if hovered {
                [0.98, 0.85, 0.25, 1.0]
            } else {
                [0.48, 0.52, 0.60, 1.0]
            };
            Self::push_bordered_box(&mut verts, btn.x, btn.y, btn.w, btn.h, fill, border, 2.0);

            let lbl_scale = 2.0;
            let lbl_w = btn.label.chars().count() as f32 * 8.0 * lbl_scale;
            let lx = btn.x + (btn.w - lbl_w) * 0.5;
            let ly = btn.y + (btn.h - 8.0 * lbl_scale) * 0.5;
            labels.push((lx, ly, lbl_scale, btn.label.to_string()));
        }

        self.flush_quads(screen_w, screen_h, &verts);
        for (lx, ly, scale, txt) in labels {
            text.draw_lines(screen_w, screen_h, lx, ly, scale, &[txt]);
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn push_segmented_bar(
        verts: &mut Vec<RectVertex>,
        x: f32,
        y: f32,
        segments: usize,
        value: f32,
        max_value: f32,
        fill_color: [f32; 4],
        empty_color: [f32; 4],
    ) {
        let icon_w = 14.0;
        let icon_h = 13.0;
        let gap = 3.0;
        let per_seg = max_value / segments as f32;

        for i in 0..segments {
            let sx = x + i as f32 * (icon_w + gap);
            Self::push_bordered_box(
                verts,
                sx,
                y,
                icon_w,
                icon_h,
                empty_color,
                [0.08, 0.08, 0.10, 0.95],
                1.5,
            );
            let seg_min = i as f32 * per_seg;
            let frac = ((value - seg_min) / per_seg).clamp(0.0, 1.0);
            if frac > 0.0 {
                let inner_w = (icon_w - 3.0) * frac;
                Self::push_rect(verts, sx + 1.5, y + 1.5, inner_w, icon_h - 3.0, fill_color);
            }
        }
    }

    fn push_item_icon(
        verts: &mut Vec<RectVertex>,
        labels: &mut Vec<(f32, f32, f32, String)>,
        x: f32,
        y: f32,
        stack: ItemStack,
    ) {
        let def = stack.item.def();
        let pad = 8.0;
        let icon_size = SLOT_SIZE - pad * 2.0;

        Self::push_rect(
            verts,
            x + pad + 2.0,
            y + pad + 2.0,
            icon_size,
            icon_size,
            [0.03, 0.03, 0.04, 0.85],
        );
        Self::push_rect(
            verts,
            x + pad,
            y + pad,
            icon_size,
            icon_size,
            [def.color[0], def.color[1], def.color[2], 1.0],
        );

        labels.push((x + 6.0, y + 6.0, 1.0, def.short_label.to_string()));
        if stack.count > 1 {
            labels.push((x + 22.0, y + 29.0, 1.2, format!("{}", stack.count)));
        }
    }

    fn push_bordered_box(
        verts: &mut Vec<RectVertex>,
        x: f32,
        y: f32,
        w: f32,
        h: f32,
        fill: [f32; 4],
        border: [f32; 4],
        t: f32,
    ) {
        Self::push_rect(verts, x, y, w, h, border);
        Self::push_rect(verts, x + t, y + t, w - 2.0 * t, h - 2.0 * t, fill);
    }

    fn push_rect(verts: &mut Vec<RectVertex>, x: f32, y: f32, w: f32, h: f32, color: [f32; 4]) {
        if verts.len() + 4 > MAX_UI_QUADS * 4 {
            return;
        }
        verts.push(RectVertex { pos: [x, y], color });
        verts.push(RectVertex {
            pos: [x + w, y],
            color,
        });
        verts.push(RectVertex {
            pos: [x + w, y + h],
            color,
        });
        verts.push(RectVertex {
            pos: [x, y + h],
            color,
        });
    }

    fn flush_quads(&self, screen_w: f32, screen_h: f32, verts: &[RectVertex]) {
        let quad_count = (verts.len() / 4).min(MAX_UI_QUADS);
        if quad_count == 0 {
            return;
        }

        self.shader.bind();
        unsafe {
            let c_name = std::ffi::CString::new("uScreenSize").unwrap();
            let loc = gl::GetUniformLocation(self.shader.id, c_name.as_ptr());
            gl::Uniform2f(loc, screen_w, screen_h);

            gl::Disable(gl::DEPTH_TEST);
            gl::Disable(gl::CULL_FACE);

            gl::BindVertexArray(self.vao);
            gl::BindBuffer(gl::ARRAY_BUFFER, self.vbo);
            gl::BufferSubData(
                gl::ARRAY_BUFFER,
                0,
                (quad_count * 4 * size_of::<RectVertex>()) as isize,
                verts.as_ptr() as *const _,
            );
            gl::DrawElements(
                gl::TRIANGLES,
                (quad_count * 6) as i32,
                gl::UNSIGNED_INT,
                std::ptr::null(),
            );
            gl::BindVertexArray(0);

            gl::Enable(gl::CULL_FACE);
            gl::Enable(gl::DEPTH_TEST);
        }
    }
}

impl Drop for UiRenderer {
    fn drop(&mut self) {
        unsafe {
            gl::DeleteBuffers(1, &self.ebo);
            gl::DeleteBuffers(1, &self.vbo);
            gl::DeleteVertexArrays(1, &self.vao);
        }
    }
}
