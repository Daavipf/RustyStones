use crate::infrastructure::ui_menu::{GameOverLayout, MainMenuLayout, PauseMenuLayout};

use super::hud_primitives::{
    draw_centered_text, draw_menu_button, draw_text, push_quad, HudVertex, UiRenderContext,
};

pub fn build_main_menu_vertices(
    verts: &mut Vec<HudVertex>,
    width: f32,
    height: f32,
    ui: &UiRenderContext<'_>,
) {
    push_quad(
        verts,
        0.0,
        0.0,
        width,
        height,
        [0.0; 4],
        [0.04, 0.06, 0.10, 0.36],
        0.0,
    );
    let layout = MainMenuLayout::compute(width, height);

    draw_centered_text(
        verts,
        "RUSTCRAFT VOXEL",
        layout.title_pos.0,
        layout.title_pos.1,
        3.6,
        [0.96, 0.97, 1.0, 1.0],
    );
    draw_centered_text(
        verts,
        "MOTOR VOXEL PROCEDURAL EM RUST & OPENGL",
        layout.subtitle_pos.0,
        layout.subtitle_pos.1,
        1.6,
        [0.78, 0.86, 0.95, 0.95],
    );
    draw_text(
        verts,
        "SEED DO MUNDO (OPCIONAL):",
        layout.seed_label_pos.0,
        layout.seed_label_pos.1,
        1.6,
        [0.92, 0.93, 0.96, 0.95],
    );

    let sr = layout.seed_input_rect;
    let input_hovered = sr.contains(ui.cursor_pos.0, ui.cursor_pos.1);
    let focus_border = if ui.seed_field_state.is_focused {
        [0.36, 0.78, 0.44, 1.0]
    } else if input_hovered {
        [0.75, 0.78, 0.85, 0.95]
    } else {
        [0.42, 0.44, 0.50, 0.90]
    };

    push_quad(
        verts,
        sr.x - 2.0,
        sr.y - 2.0,
        sr.w + 4.0,
        sr.h + 4.0,
        [0.0; 4],
        focus_border,
        0.0,
    );
    push_quad(
        verts,
        sr.x,
        sr.y,
        sr.w,
        sr.h,
        [0.0; 4],
        [0.09, 0.10, 0.13, 0.94],
        0.0,
    );

    let display_seed = ui.seed_field_state.display_text(ui.launch_config);
    let text_scale = 2.0;
    let text_y = sr.y + (sr.h - 8.0 * text_scale) * 0.5;
    if display_seed.is_empty() {
        draw_text(
            verts,
            "Seed padrao (42)...",
            sr.x + 12.0,
            text_y,
            text_scale,
            [0.52, 0.55, 0.62, 0.85],
        );
    } else {
        draw_text(
            verts,
            &display_seed,
            sr.x + 12.0,
            text_y,
            text_scale,
            [1.0; 4],
        );
    }

    let resolved_hint = format!("SEED EFETIVA: {}", ui.launch_config.seed);
    draw_text(
        verts,
        &resolved_hint,
        layout.seed_hint_pos.0,
        layout.seed_hint_pos.1,
        1.4,
        [0.75, 0.80, 0.88, 0.88],
    );

    draw_menu_button(
        verts,
        &layout.randomize_button,
        ui.cursor_pos,
        [0.26, 0.36, 0.52, 0.96],
    );
    draw_menu_button(
        verts,
        &layout.play_button,
        ui.cursor_pos,
        [0.22, 0.52, 0.28, 0.96],
    );
    draw_menu_button(
        verts,
        &layout.exit_button,
        ui.cursor_pos,
        [0.52, 0.22, 0.22, 0.96],
    );
}

pub fn build_pause_menu_vertices(
    verts: &mut Vec<HudVertex>,
    width: f32,
    height: f32,
    cursor_pos: (f32, f32),
) {
    push_quad(
        verts,
        0.0,
        0.0,
        width,
        height,
        [0.0; 4],
        [0.0, 0.0, 0.0, 0.55],
        0.0,
    );
    let layout = PauseMenuLayout::compute(width, height);

    draw_centered_text(
        verts,
        "JOGO PAUSADO",
        layout.title_pos.0,
        layout.title_pos.1,
        3.2,
        [1.0; 4],
    );
    draw_menu_button(
        verts,
        &layout.resume_button,
        cursor_pos,
        [0.22, 0.50, 0.28, 0.96],
    );
    draw_menu_button(
        verts,
        &layout.quit_to_menu_button,
        cursor_pos,
        [0.46, 0.26, 0.22, 0.96],
    );
}

pub fn build_game_over_vertices(
    verts: &mut Vec<HudVertex>,
    width: f32,
    height: f32,
    cursor_pos: (f32, f32),
) {
    push_quad(
        verts,
        0.0,
        0.0,
        width,
        height,
        [0.0; 4],
        [0.45, 0.02, 0.02, 0.55],
        0.0,
    );
    let layout = GameOverLayout::compute(width, height);

    draw_centered_text(
        verts,
        "VOCE MORREU!",
        layout.title_pos.0,
        layout.title_pos.1,
        3.6,
        [1.0, 0.88, 0.88, 1.0],
    );
    draw_centered_text(
        verts,
        "SEUS ITENS FORAM PERDIDOS NA QUEDA",
        layout.subtitle_pos.0,
        layout.subtitle_pos.1,
        1.6,
        [0.95, 0.72, 0.72, 0.95],
    );
    draw_menu_button(
        verts,
        &layout.respawn_button,
        cursor_pos,
        [0.24, 0.52, 0.30, 0.96],
    );
    draw_menu_button(
        verts,
        &layout.main_menu_button,
        cursor_pos,
        [0.36, 0.36, 0.42, 0.96],
    );
}
