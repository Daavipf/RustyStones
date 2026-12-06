mod process_window_event;
mod sample_continuous_input;

pub use process_window_event::process_window_event;
pub use sample_continuous_input::sample_continuous_input;

use crate::application::game_state::GameState;
use crate::application::launch_config::WorldLaunchConfig;
use crate::application::session::WorldSession;
use crate::infrastructure::ui_menu::SeedInputFieldState;

/// Contexto mutável compartilhado durante o despacho de eventos da janela GLFW.
pub struct WindowInputContext<'a> {
    pub gl: &'a glow::Context,
    pub window: &'a mut glfw::PWindow,
    pub game_state: &'a mut GameState,
    pub session: &'a mut WorldSession,
    pub launch_config: &'a mut WorldLaunchConfig,
    pub seed_field_state: &'a mut SeedInputFieldState,
    pub inventory_open: &'a mut bool,
    pub debug_overlay_open: &'a mut bool,
    pub viewport_size: &'a mut (f32, f32),
    pub cursor_screen_pos: &'a mut (f32, f32),
    pub last_cursor: &'a mut Option<(f64, f64)>,
    pub sync_cursor: fn(&mut glfw::PWindow, GameState, bool, &mut Option<(f64, f64)>),
}
