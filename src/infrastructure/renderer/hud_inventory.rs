use crate::infrastructure::{
    texture_loader::{TextureAtlas, UiAtlas},
    ui_menu::{InventoryLayout, UiRect, UiSlotTarget},
};

use super::hud_primitives::{draw_stack_in_slot, draw_text, push_quad, HudVertex, UiRenderContext};

fn draw_crafting_arrow(verts: &mut Vec<HudVertex>, r: UiRect, active: bool) {
    let color = if active {
        [0.42, 0.84, 0.48, 0.96]
    } else {
        [0.48, 0.48, 0.54, 0.90]
    };

    // Haste horizontal da seta
    let shaft_w = r.w * 0.62;
    let shaft_h = r.h * 0.36;
    let shaft_y = r.y + (r.h - shaft_h) * 0.5;
    push_quad(verts, r.x, shaft_y, shaft_w, shaft_h, [0.0; 4], color, 0.0);

    // Ponta triangular escalonada em pixel-art
    let tip_x = r.x + shaft_w;
    let tip_w = r.w - shaft_w;
    let steps = 4usize;
    for i in 0..steps {
        let t = i as f32 / steps as f32;
        let slice_w = (tip_w / steps as f32).ceil();
        let slice_h = r.h * (1.0 - t * 0.78);
        let sx = tip_x + i as f32 * (tip_w / steps as f32);
        let sy = r.y + (r.h - slice_h) * 0.5;
        push_quad(verts, sx, sy, slice_w, slice_h, [0.0; 4], color, 0.0);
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
    let crafting = ui.crafting;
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

    let layout = InventoryLayout::compute(width, height, ui.active_overlay);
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
        layout.title,
        layout.panel_x + 16.0,
        layout.panel_y + 10.0,
        1.6,
        [0.92, 0.92, 0.95, 1.0],
    );
    draw_text(
        verts,
        "ESC / E",
        layout.panel_x + layout.panel_w - 16.0 - 7.0 * 8.0 * 1.4,
        layout.panel_y + 11.0,
        1.4,
        [0.65, 0.67, 0.74, 0.9],
    );

    let hovered = layout.hit_test(cursor_pos.0, cursor_pos.1);

    // 1. Grade de entrada de crafting (2x2 ou 3x3)
    for idx in 0..layout.crafting_input_count {
        let r = layout.crafting_input_rects[idx];
        let is_hovered = hovered == Some(UiSlotTarget::CraftingInput(idx));
        let bg = if is_hovered {
            [0.34, 0.34, 0.40, 0.95]
        } else {
            [0.22, 0.22, 0.26, 0.90]
        };
        push_quad(verts, r.x, r.y, r.w, r.h, [0.0; 4], bg, 0.0);

        if let Some(Some(stack)) = crafting.input_slots.get(idx).copied() {
            draw_stack_in_slot(verts, atlas, ui_atlas, r.x, r.y, r.w, stack);
        }
    }

    // 2. Seta indicativa e slot de saída (preview do resultado)
    draw_crafting_arrow(verts, layout.arrow_rect, crafting.output_slot.is_some());

    let out_r = layout.crafting_output_rect;
    let out_hovered = hovered == Some(UiSlotTarget::CraftingOutput);
    let out_border = if crafting.output_slot.is_some() {
        [0.42, 0.72, 0.46, 0.95]
    } else {
        [0.32, 0.32, 0.38, 0.90]
    };
    push_quad(
        verts,
        out_r.x - 2.0,
        out_r.y - 2.0,
        out_r.w + 4.0,
        out_r.h + 4.0,
        [0.0; 4],
        out_border,
        0.0,
    );
    let out_bg = if out_hovered {
        [0.34, 0.36, 0.42, 0.96]
    } else {
        [0.20, 0.21, 0.25, 0.94]
    };
    push_quad(
        verts, out_r.x, out_r.y, out_r.w, out_r.h, [0.0; 4], out_bg, 0.0,
    );

    if let Some(out_stack) = crafting.output_slot {
        draw_stack_in_slot(verts, atlas, ui_atlas, out_r.x, out_r.y, out_r.w, out_stack);
    }

    // 3. Slots do inventário (9..36 interno + 0..9 hotbar)
    for (idx, r) in layout.slot_rects.iter().enumerate() {
        let is_hovered = hovered == Some(UiSlotTarget::Inventory(idx));
        let bg = if is_hovered {
            [0.34, 0.34, 0.40, 0.95]
        } else {
            [0.22, 0.22, 0.26, 0.90]
        };
        push_quad(verts, r.x, r.y, r.w, r.h, [0.0; 4], bg, 0.0);

        if let Some(stack) = inventory.slots[idx] {
            draw_stack_in_slot(verts, atlas, ui_atlas, r.x, r.y, r.w, stack);
        }
    }

    // 4. Tooltip unificado ao passar o mouse sobre qualquer slot ocupado
    if inventory.cursor_stack.is_none() {
        let hovered_stack = match hovered {
            Some(UiSlotTarget::Inventory(idx)) => inventory.slots[idx],
            Some(UiSlotTarget::CraftingInput(idx)) => {
                crafting.input_slots.get(idx).copied().flatten()
            }
            Some(UiSlotTarget::CraftingOutput) => crafting.output_slot,
            None => None,
        };

        if let Some(stack) = hovered_stack {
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

    // 5. Item preso ao cursor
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
