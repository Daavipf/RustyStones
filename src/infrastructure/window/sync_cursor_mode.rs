use crate::application::game_state::{ActiveUiOverlay, GameState};
use glfw::CursorMode;

/// Sincroniza o modo do cursor GLFW com o estado da aplicação e o overlay modal ativo.
pub fn sync_cursor_mode(
    window: &mut glfw::PWindow,
    game_state: GameState,
    active_overlay: ActiveUiOverlay,
    last_cursor: &mut Option<(f64, f64)>,
) {
    let desired = if game_state.requires_captured_cursor() && !active_overlay.is_open() {
        CursorMode::Disabled
    } else {
        CursorMode::Normal
    };

    if window.get_cursor_mode() != desired {
        window.set_cursor_mode(desired);
        *last_cursor = None;
    }
}
