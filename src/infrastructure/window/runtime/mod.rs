mod advance_timers;
mod apply_menu_action;
mod build_debug_overlay_info;
mod compute_mvp;
mod initialize;
mod poll_events;
mod render_frame;
mod run;
mod tick_gameplay;

use std::time::Instant;

use glfw::WindowEvent;

use crate::application::game_state::GameState;
use crate::application::launch_config::WorldLaunchConfig;
use crate::application::session::WorldSession;
use crate::application::world_service::WorldService;
use crate::infrastructure::procedural_generator::ProceduralWorldGenerator;
use crate::infrastructure::renderer::{DebugOverlayInfo, GlRenderer};
use crate::infrastructure::ui_menu::SeedInputFieldState;

use crate::ecs::{Schedule, World};

/// Estado completo de execução da janela, renderizador e sessão de mundo.
pub struct AppRuntime {
    pub(super) glfw: glfw::Glfw,
    pub(super) window: glfw::PWindow,
    pub(super) events: glfw::GlfwReceiver<(f64, WindowEvent)>,
    pub(super) gl: glow::Context,
    pub(super) renderer: GlRenderer,
    pub(super) world: WorldService<ProceduralWorldGenerator>,
    pub(super) session: WorldSession,
    pub(super) ecs_world: World,       // <-- Novo campo ECS
    pub(super) ecs_schedule: Schedule, // <-- Novo campo ECS
    pub(super) game_state: GameState,
    pub(super) launch_config: WorldLaunchConfig,
    pub(super) seed_field_state: SeedInputFieldState,
    pub(super) hud_text: String,
    pub(super) last_frame: Instant,
    pub(super) fps_timer: Instant,
    pub(super) frame_count: u32,
    pub(super) panoramic_time: f32,
    pub(super) last_cursor: Option<(f64, f64)>,
    pub(super) viewport_size: (f32, f32),
    pub(super) cursor_screen_pos: (f32, f32),
    pub(super) damage_flash: f32,
    pub(super) debug_overlay_open: bool,
    pub(super) current_fps: f32,
    pub(super) debug_info: DebugOverlayInfo,
}
