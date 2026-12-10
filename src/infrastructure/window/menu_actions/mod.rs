mod execute_menu_action;
mod reset_world_session;
mod sync_world_meshes_budget;
mod sync_world_meshes_to_gpu;

pub use execute_menu_action::execute_menu_action;
pub use reset_world_session::reset_world_session;
pub use sync_world_meshes_budget::sync_world_meshes_budget;
pub use sync_world_meshes_to_gpu::sync_world_meshes_to_gpu;

use crate::application::game_state::{ActiveUiOverlay, GameState};
use crate::application::launch_config::WorldLaunchConfig;
use crate::application::session::WorldSession;
use crate::application::world_service::WorldService;
use crate::infrastructure::procedural_generator::ProceduralWorldGenerator;
use crate::infrastructure::renderer::GlRenderer;
use crate::infrastructure::ui_menu::SeedInputFieldState;

/// Contexto mutável para execução das ações disparadas pelos menus de UI.
pub struct MenuActionContext<'a> {
    pub gl: &'a glow::Context,
    pub window: &'a mut glfw::PWindow,
    pub renderer: &'a mut GlRenderer,
    pub world: &'a mut WorldService<ProceduralWorldGenerator>,
    pub session: &'a mut WorldSession,
    pub game_state: &'a mut GameState,
    pub launch_config: &'a mut WorldLaunchConfig,
    pub seed_field_state: &'a mut SeedInputFieldState,
    pub damage_flash: &'a mut f32,
    pub panoramic_time: &'a mut f32,
    pub last_cursor: &'a mut Option<(f64, f64)>,
    pub sync_cursor: fn(&mut glfw::PWindow, GameState, ActiveUiOverlay, &mut Option<(f64, f64)>),
    pub ecs_world: &'a mut crate::ecs::World,
}
