use glfw::{Action, CursorMode, Key, MouseButton, WindowEvent};
use glow::HasContext;

use super::WindowInputContext;
use crate::application::game_state::GameState;
use crate::domain::ports::InputState;
use crate::infrastructure::ui_menu::{
    GameOverLayout, InventoryLayout, MainMenuLayout, MenuAction, PauseMenuLayout, UiSlotTarget,
};

/// Processa um único `WindowEvent`, atualizando o `InputState` do frame,
/// o tamanho em cache da viewport e retornando eventual `MenuAction`.
pub fn process_window_event(
    event: WindowEvent,
    ctx: &mut WindowInputContext<'_>,
    input: &mut InputState,
) -> Option<MenuAction> {
    let mut pending_menu_action = None;

    match event {
        WindowEvent::Focus(focused) => {
            *ctx.last_cursor = None;
            if !focused
                && *ctx.game_state == GameState::Playing
                && !ctx.session.is_ui_open()
                && ctx.window.get_cursor_mode() == CursorMode::Disabled
            {
                ctx.window.set_cursor_mode(CursorMode::Normal);
            }
        }
        WindowEvent::Key(Key::Escape, _, Action::Press, _) => {
            if *ctx.game_state == GameState::Playing && ctx.session.is_ui_open() {
                ctx.session.close_active_ui();
                (ctx.sync_cursor)(
                    ctx.window,
                    *ctx.game_state,
                    ctx.session.active_overlay,
                    ctx.last_cursor,
                );
            } else if ctx.game_state.toggle_pause() {
                (ctx.sync_cursor)(
                    ctx.window,
                    *ctx.game_state,
                    ctx.session.active_overlay,
                    ctx.last_cursor,
                );
            }
        }
        WindowEvent::Key(Key::E, _, Action::Press, _) if *ctx.game_state == GameState::Playing => {
            if ctx.session.is_ui_open() {
                ctx.session.close_active_ui();
            } else {
                ctx.session.open_player_inventory();
            }
            (ctx.sync_cursor)(
                ctx.window,
                *ctx.game_state,
                ctx.session.active_overlay,
                ctx.last_cursor,
            );
        }
        WindowEvent::Char(ch) if *ctx.game_state == GameState::MainMenu => {
            ctx.seed_field_state.on_char_input(ch, ctx.launch_config);
        }
        WindowEvent::Key(Key::Backspace, _, Action::Press | Action::Repeat, _)
            if *ctx.game_state == GameState::MainMenu =>
        {
            ctx.seed_field_state.on_backspace(ctx.launch_config);
        }
        WindowEvent::Key(Key::Enter, _, Action::Press, _)
            if *ctx.game_state == GameState::MainMenu && ctx.seed_field_state.is_focused =>
        {
            pending_menu_action = Some(MenuAction::StartWorld);
        }
        WindowEvent::Key(Key::F3, _, Action::Press, _) if *ctx.game_state == GameState::Playing => {
            *ctx.debug_overlay_open = !*ctx.debug_overlay_open;
        }
        WindowEvent::Key(Key::F5, _, Action::Press, _)
            if *ctx.game_state == GameState::Playing && !ctx.session.is_ui_open() =>
        {
            ctx.session.player.toggle_camera_mode();
        }
        WindowEvent::Key(key, _, Action::Press, _) if *ctx.game_state == GameState::Playing => {
            let slot = match key {
                Key::Num1 => Some(0),
                Key::Num2 => Some(1),
                Key::Num3 => Some(2),
                Key::Num4 => Some(3),
                Key::Num5 => Some(4),
                Key::Num6 => Some(5),
                Key::Num7 => Some(6),
                Key::Num8 => Some(7),
                Key::Num9 => Some(8),
                _ => None,
            };
            if let Some(s) = slot {
                ctx.session.inventory.selected_hotbar = s;
            }
        }
        WindowEvent::Scroll(_, yoffset)
            if *ctx.game_state == GameState::Playing && !ctx.session.is_ui_open() =>
        {
            let delta = if yoffset > 0.0 { -1 } else { 1 };
            ctx.session.inventory.selected_hotbar =
                (ctx.session.inventory.selected_hotbar as isize + delta).rem_euclid(9) as usize;
        }
        WindowEvent::MouseButton(button, Action::Press, _) => {
            if *ctx.game_state == GameState::Playing {
                if ctx.session.is_ui_open() {
                    let layout = InventoryLayout::compute(
                        ctx.viewport_size.0,
                        ctx.viewport_size.1,
                        ctx.session.active_overlay,
                    );
                    if let Some(target) =
                        layout.hit_test(ctx.cursor_screen_pos.0, ctx.cursor_screen_pos.1)
                    {
                        let right_click = match button {
                            MouseButton::Button1 => Some(false),
                            MouseButton::Button2 => Some(true),
                            _ => None,
                        };
                        if let Some(is_right) = right_click {
                            match target {
                                UiSlotTarget::Inventory(slot_idx) => {
                                    ctx.session.inventory.handle_slot_click(slot_idx, is_right);
                                }
                                UiSlotTarget::CraftingInput(input_idx) => {
                                    ctx.session.click_crafting_input(input_idx, is_right);
                                }
                                UiSlotTarget::CraftingOutput => {
                                    ctx.session.click_crafting_output();
                                }
                            }
                        }
                    }
                } else if ctx.window.get_cursor_mode() != CursorMode::Disabled {
                    (ctx.sync_cursor)(
                        ctx.window,
                        *ctx.game_state,
                        ctx.session.active_overlay,
                        ctx.last_cursor,
                    );
                } else {
                    match button {
                        MouseButton::Button1 => input.primary_action = true,
                        MouseButton::Button2 => input.secondary_action = true,
                        _ => {}
                    }
                }
            } else if button == MouseButton::Button1 {
                let (mx, my) = *ctx.cursor_screen_pos;
                let (vw, vh) = *ctx.viewport_size;
                pending_menu_action = match *ctx.game_state {
                    GameState::MainMenu => {
                        MainMenuLayout::compute(vw, vh).handle_click(mx, my, ctx.seed_field_state)
                    }
                    GameState::Paused => PauseMenuLayout::compute(vw, vh).handle_click(mx, my),
                    GameState::GameOver => GameOverLayout::compute(vw, vh).handle_click(mx, my),
                    GameState::Playing => None,
                };
            }
        }
        WindowEvent::FramebufferSize(w, h) if h > 0 => {
            *ctx.viewport_size = (w as f32, h as f32);
            unsafe {
                ctx.gl.viewport(0, 0, w, h);
            }
        }
        WindowEvent::CursorPos(xpos, ypos) => {
            *ctx.cursor_screen_pos = (xpos as f32, ypos as f32);
            if *ctx.game_state == GameState::Playing
                && !ctx.session.is_ui_open()
                && ctx.window.get_cursor_mode() == CursorMode::Disabled
            {
                if let Some((lx, ly)) = *ctx.last_cursor {
                    let dx = (xpos - lx) as f32;
                    let dy = (ypos - ly) as f32;
                    if dx.abs() < 350.0 && dy.abs() < 350.0 {
                        input.mouse_delta_x += dx;
                        input.mouse_delta_y += dy;
                    }
                }
                *ctx.last_cursor = Some((xpos, ypos));
            }
        }
        _ => {}
    }

    pending_menu_action
}
