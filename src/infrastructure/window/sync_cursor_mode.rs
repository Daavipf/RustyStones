use crate::application::game_state::GameState;
use glfw::CursorMode;

/// Sincroniza o modo do cursor GLFW com o estado atual da máquina de estados e do inventário.
pub fn sync_cursor_mode(
    window: &mut glfw::PWindow,
    game_state: GameState,
    inventory_open: bool,
    last_cursor: &mut Option<(f64, f64)>,
) {
    let desired = if game_state.requires_captured_cursor() && !inventory_open {
        CursorMode::Disabled
    } else {
        CursorMode::Normal
    };

    if window.get_cursor_mode() != desired {
        window.set_cursor_mode(desired);
        *last_cursor = None;
    }
}
