use crate::infrastructure::{
    texture_loader::{TextureAtlas, UiAtlas},
    ui_menu::InventoryLayout,
};

use super::hud_primitives::{draw_stack_in_slot, draw_text, push_quad, HudVertex, UiRenderContext};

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
