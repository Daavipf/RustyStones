use crate::infrastructure::texture_loader::{TextureAtlas, UiAtlas};

use super::hud_primitives::{draw_stack_in_slot, draw_text, push_quad, HudVertex, UiRenderContext};

pub struct InventoryLayout {
    pub panel_x: f32,
    pub panel_y: f32,
    pub panel_w: f32,
    pub panel_h: f32,
    pub slot_size: f32,
    pub slot_rects: [(f32, f32, f32, f32); 36],
}

impl InventoryLayout {
    pub fn compute(width: f32, height: f32) -> Self {
        let cols = 9usize;
        let slot_size = 46.0;
        let gap = 6.0;
        let pad = 16.0;
        let section_gap = 16.0;

        let panel_w = cols as f32 * slot_size + (cols - 1) as f32 * gap + pad * 2.0;
        let panel_h = 34.0 + 4.0 * slot_size + 3.0 * gap + section_gap + pad;
        let panel_x = ((width - panel_w) * 0.5).floor();
        let panel_y = ((height - panel_h) * 0.5).floor();

        let mut slot_rects = [(0.0, 0.0, 0.0, 0.0); 36];

        // Slots 9..36: Grade interna 3x9
        let grid_start_y = panel_y + 34.0;
        for row in 0..3 {
            for col in 0..cols {
                let idx = 9 + row * cols + col;
                let sx = panel_x + pad + col as f32 * (slot_size + gap);
                let sy = grid_start_y + row as f32 * (slot_size + gap);
                slot_rects[idx] = (sx, sy, slot_size, slot_size);
            }
        }

        // Slots 0..9: Hotbar na base do painel do inventário
        let hotbar_y = grid_start_y + 3.0 * (slot_size + gap) + section_gap - gap;
        for col in 0..cols {
            let sx = panel_x + pad + col as f32 * (slot_size + gap);
            slot_rects[col] = (sx, hotbar_y, slot_size, slot_size);
        }

        Self {
            panel_x,
            panel_y,
            panel_w,
            panel_h,
            slot_size,
            slot_rects,
        }
    }

    pub fn slot_at(&self, mx: f32, my: f32) -> Option<usize> {
        self.slot_rects
            .iter()
            .position(|&(x, y, w, h)| mx >= x && mx <= x + w && my >= y && my <= y + h)
    }
}

pub fn build_inventory_overlay_vertices(
    verts: &mut Vec<HudVertex>,
    atlas: &TextureAtlas,
    ui_atlas: &UiAtlas,
    width: f32,
    height: f32,
    ui: &UiRenderContext<'_>,
) {
    let inventory = ui.inventory;
    let cursor_pos = ui.cursor_pos;

    push_quad(
        verts,
        0.0,
        0.0,
        width,
        height,
        [0.0; 4],
        [0.0, 0.0, 0.0, 0.58],
        0.0,
    );

    let layout = InventoryLayout::compute(width, height);
    push_quad(
        verts,
        layout.panel_x,
        layout.panel_y,
        layout.panel_w,
        layout.panel_h,
        [0.0; 4],
        [0.14, 0.14, 0.17, 0.96],
        0.0,
    );
    draw_text(
        verts,
        "INVENTARIO (E PARA FECHAR)",
        layout.panel_x + 16.0,
        layout.panel_y + 10.0,
        1.6,
        [0.92, 0.92, 0.95, 1.0],
    );

    let hovered = layout.slot_at(cursor_pos.0, cursor_pos.1);

    for (idx, &(sx, sy, sw, sh)) in layout.slot_rects.iter().enumerate() {
        let bg = if hovered == Some(idx) {
            [0.34, 0.34, 0.40, 0.95]
        } else {
            [0.22, 0.22, 0.26, 0.90]
        };
        push_quad(verts, sx, sy, sw, sh, [0.0; 4], bg, 0.0);

        if let Some(stack) = inventory.slots[idx] {
            draw_stack_in_slot(verts, atlas, ui_atlas, sx, sy, sw, stack);
        }
    }

    if inventory.cursor_stack.is_none() {
        if let Some(h_idx) = hovered {
            if let Some(stack) = inventory.slots[h_idx] {
                draw_text(
                    verts,
                    stack.item.name(),
                    cursor_pos.0 + 14.0,
                    cursor_pos.1 - 14.0,
                    1.8,
                    [1.0, 0.95, 0.6, 1.0],
                );
            }
        }
    }

    if let Some(cur_stack) = inventory.cursor_stack {
        let half = layout.slot_size * 0.5;
        draw_stack_in_slot(
            verts,
            atlas,
            ui_atlas,
            cursor_pos.0 - half,
            cursor_pos.1 - half,
            layout.slot_size,
            cur_stack,
        );
    }
}
