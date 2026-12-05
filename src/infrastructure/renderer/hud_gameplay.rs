use crate::application::game_state::GameState;
use crate::infrastructure::texture_loader::{TextureAtlas, UiAtlas};

use super::hud_inventory::build_inventory_overlay_vertices;
use super::hud_primitives::{
    draw_stack_in_slot, draw_text, push_quad, DebugOverlayInfo, HudVertex, UiRenderContext,
};

fn draw_debug_overlay(verts: &mut Vec<HudVertex>, viewport_width: f32, debug: &DebugOverlayInfo) {
    let scale = 1.6;
    let char_w = 8.0 * scale;
    let line_height = 18.0;
    let pad_x = 4.0;
    let pad_y = 2.0;
    let margin = 10.0;
    let bg_color = [0.10, 0.10, 0.12, 0.62];
    let text_color = [0.95, 0.95, 0.95, 0.98];

    // Coluna Esquerda
    let mut y_left = margin;
    for line in &debug.left_lines {
        if !line.is_empty() {
            let text_w = line.chars().count() as f32 * char_w;
            push_quad(
                verts,
                margin - pad_x,
                y_left - pad_y,
                text_w + pad_x * 2.0,
                line_height,
                [0.0; 4],
                bg_color,
                0.0,
            );
            draw_text(verts, line, margin, y_left, scale, text_color);
        }
        y_left += line_height;
    }

    // Coluna Direita
    let mut y_right = margin;
    for line in &debug.right_lines {
        if !line.is_empty() {
            let text_w = line.chars().count() as f32 * char_w;
            let x = (viewport_width - margin - text_w).floor();
            push_quad(
                verts,
                x - pad_x,
                y_right - pad_y,
                text_w + pad_x * 2.0,
                line_height,
                [0.0; 4],
                bg_color,
                0.0,
            );
            draw_text(verts, line, x, y_right, scale, text_color);
        }
        y_right += line_height;
    }
}

pub fn build_gameplay_hud_vertices(
    verts: &mut Vec<HudVertex>,
    atlas: &TextureAtlas,
    ui_atlas: &UiAtlas,
    width: f32,
    height: f32,
    ui: &UiRenderContext<'_>,
) {
    let inventory = ui.inventory;

    // 1. Texto HUD superior esquerdo ou Tela de Debug (F3)
    if let Some(debug) = ui.debug_info {
        draw_debug_overlay(verts, width, debug);
    } else {
        draw_text(
            verts,
            ui.hud_debug_text,
            14.0,
            14.0,
            2.0,
            [1.0, 1.0, 1.0, 0.95],
        );
    }

    // 2. Mira (Crosshair) centralizada (somente em Playing e com inventário fechado)
    // ... restante do arquivo inalterado

    // 2. Mira (Crosshair) centralizada (somente em Playing e com inventário fechado)
    if ui.game_state == GameState::Playing && !ui.inventory_open {
        let cx = (width * 0.5).floor();
        let cy = (height * 0.5).floor();
        push_quad(
            verts,
            cx - 9.0,
            cy - 1.0,
            18.0,
            2.0,
            [0.0; 4],
            [0.95, 0.95, 0.95, 0.85],
            0.0,
        );
        push_quad(
            verts,
            cx - 1.0,
            cy - 9.0,
            2.0,
            18.0,
            [0.0; 4],
            [0.95, 0.95, 0.95, 0.85],
            0.0,
        );
    }

    // 3. Hotbar na parte inferior da tela
    let hotbar = inventory.hotbar_slice();
    let slot_size = 48.0;
    let slot_gap = 6.0;
    let padding = 6.0;
    let num_slots = hotbar.len() as f32;
    let bar_w = num_slots * slot_size + (num_slots - 1.0).max(0.0) * slot_gap + padding * 2.0;
    let bar_h = slot_size + padding * 2.0;
    let bar_x = ((width - bar_w) * 0.5).floor();
    let bar_y = (height - bar_h - 18.0).floor();

    push_quad(
        verts,
        bar_x,
        bar_y,
        bar_w,
        bar_h,
        [0.0; 4],
        [0.08, 0.08, 0.1, 0.72],
        0.0,
    );

    for (i, slot_opt) in hotbar.iter().enumerate() {
        let sx = bar_x + padding + i as f32 * (slot_size + slot_gap);
        let sy = bar_y + padding;

        if i == inventory.selected_hotbar {
            push_quad(
                verts,
                sx - 3.0,
                sy - 3.0,
                slot_size + 6.0,
                slot_size + 6.0,
                [0.0; 4],
                [1.0, 1.0, 1.0, 0.95],
                0.0,
            );
        }
        push_quad(
            verts,
            sx,
            sy,
            slot_size,
            slot_size,
            [0.0; 4],
            [0.18, 0.18, 0.22, 0.85],
            0.0,
        );

        if let Some(stack) = *slot_opt {
            draw_stack_in_slot(verts, atlas, ui_atlas, sx, sy, slot_size, stack);
        }
        draw_text(
            verts,
            &format!("{}", i + 1),
            sx + 4.0,
            sy + 3.0,
            1.4,
            [0.85; 4],
        );
    }

    if !ui.inventory_open {
        if let Some(active_stack) = inventory.selected_stack() {
            let label = active_stack.item.name();
            let label_w = label.len() as f32 * 16.0;
            draw_text(
                verts,
                label,
                ((width - label_w) * 0.5).floor(),
                bar_y - 24.0,
                2.0,
                [1.0, 1.0, 1.0, 0.95],
            );
        }
    }

    // 4. Barras de Vida (10 corações) e Fome (10 pernis)
    let icon_sz = 18.0;
    let icon_step = 19.0;
    let bars_y = bar_y - 46.0;
    let hp_int = ui.health.ceil() as i32;
    let hunger_int = ui.hunger.ceil() as i32;

    for i in 0..10 {
        let threshold = (i + 1) * 2;
        let heart_tex = if hp_int >= threshold {
            "heart_full"
        } else if hp_int == threshold - 1 {
            "heart_half"
        } else {
            "heart_empty"
        };
        let huv = ui_atlas.get(heart_tex);
        push_quad(
            verts,
            bar_x + i as f32 * icon_step,
            bars_y,
            icon_sz,
            icon_sz,
            [huv.u_min, huv.v_min, huv.u_max, huv.v_max],
            [1.0; 4],
            3.0,
        );

        let hunger_tex = if hunger_int >= threshold {
            "hunger_full"
        } else if hunger_int == threshold - 1 {
            "hunger_half"
        } else {
            "hunger_empty"
        };
        let fuv = ui_atlas.get(hunger_tex);
        let fx = (bar_x + bar_w) - (i + 1) as f32 * icon_step;
        push_quad(
            verts,
            fx,
            bars_y,
            icon_sz,
            icon_sz,
            [fuv.u_min, fuv.v_min, fuv.u_max, fuv.v_max],
            [1.0; 4],
            3.0,
        );
    }

    // 5. Barra de progresso ao comer (1.2s) e flash de dano
    if let Some(progress) = ui.eat_progress {
        if progress > 0.0 {
            let (pb_w, pb_h) = (140.0, 8.0);
            let pb_x = ((width - pb_w) * 0.5).floor();
            let pb_y = (height * 0.5 + 24.0).floor();
            push_quad(
                verts,
                pb_x,
                pb_y,
                pb_w,
                pb_h,
                [0.0; 4],
                [0.1, 0.1, 0.1, 0.8],
                0.0,
            );
            push_quad(
                verts,
                pb_x + 1.0,
                pb_y + 1.0,
                (pb_w - 2.0) * progress.clamp(0.0, 1.0),
                pb_h - 2.0,
                [0.0; 4],
                [0.95, 0.72, 0.2, 0.95],
                0.0,
            );
        }
    }

    if ui.damage_flash > 0.0 {
        push_quad(
            verts,
            0.0,
            0.0,
            width,
            height,
            [0.0; 4],
            [0.85, 0.05, 0.05, (ui.damage_flash * 0.35).min(0.35)],
            0.0,
        );
    }

    // 6. Painel Modal do Inventário
    if ui.game_state == GameState::Playing && ui.inventory_open {
        build_inventory_overlay_vertices(verts, atlas, ui_atlas, width, height, ui);
    }
}
