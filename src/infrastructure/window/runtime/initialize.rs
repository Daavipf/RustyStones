use std::time::Instant;

use glam::Vec3;
use glfw::{Context, CursorMode, WindowHint};

use super::AppRuntime;
use crate::application::game_state::GameState;
use crate::application::launch_config::WorldLaunchConfig;
use crate::application::session::WorldSession;
use crate::application::world_service::WorldService;
use crate::infrastructure::procedural_generator::ProceduralWorldGenerator;
use crate::infrastructure::renderer::{DebugOverlayInfo, GlRenderer};
use crate::infrastructure::ui_menu::SeedInputFieldState;
use crate::infrastructure::window::menu_actions::sync_world_meshes_to_gpu;

use crate::domain::ports::InputState;
use crate::domain::world_time::WorldTime;
use crate::ecs::{FrameDelta, Schedule, World};

impl AppRuntime {
    /// Inicializa GLFW, contexto OpenGL 3.3 Core, `GlRenderer` e a primeira `WorldSession`.
    pub fn initialize() -> Self {
        let mut glfw = glfw::init(glfw::fail_on_errors).expect("Falha ao inicializar GLFW");

        glfw.window_hint(WindowHint::ContextVersion(3, 3));
        glfw.window_hint(WindowHint::OpenGlProfile(glfw::OpenGlProfileHint::Core));
        #[cfg(not(target_os = "windows"))]
        glfw.window_hint(WindowHint::OpenGlForwardCompat(true));

        let (mut window, events) = glfw
            .create_window(
                1280,
                720,
                "Rusty Stones - Pure Rust",
                glfw::WindowMode::Windowed,
            )
            .expect("Falha ao criar janela");

        window.make_current();
        window.set_key_polling(true);
        window.set_char_polling(true);
        window.set_cursor_pos_polling(true);
        window.set_framebuffer_size_polling(true);
        window.set_mouse_button_polling(true);
        window.set_scroll_polling(true);
        window.set_focus_polling(true);

        window.set_cursor_mode(CursorMode::Normal);
        glfw.set_swap_interval(glfw::SwapInterval::Sync(1));

        #[cfg(target_os = "windows")]
        if glfw.supports_raw_motion() {
            window.set_raw_mouse_motion(true);
        }

        let gl = unsafe {
            glow::Context::from_loader_function(|s| window.get_proc_address(s) as *const _)
        };
        let mut renderer = unsafe { GlRenderer::new(&gl).expect("Falha ao inicializar OpenGL") };

        let launch_config = WorldLaunchConfig::default();
        let generator = ProceduralWorldGenerator::new(launch_config.seed);
        let spawn_pos = Vec3::new(0.5, generator.surface_height_at(0, 0), 0.5);
        let pig_pos = Vec3::new(4.5, generator.surface_height_at(4, 4), 4.5);
        let sheep_pos = Vec3::new(-5.5, generator.surface_height_at(-6, 3), 3.5);
        let zombie_pos = Vec3::new(10.5, generator.surface_height_at(10, -8), -8.5);

        let mut world = WorldService::new(generator, 6);
        let recipe_catalog = crate::infrastructure::recipe_loader::load_recipe_catalog();
        let session = WorldSession::new(
            launch_config.seed,
            spawn_pos,
            pig_pos,
            sheep_pos,
            zombie_pos,
            recipe_catalog,
        );

        world.preload_around(session.player.position, 3);
        unsafe {
            sync_world_meshes_to_gpu(&gl, &mut renderer, &mut world, std::iter::empty());
        }

        let hud_text = format!("");

        let mut ecs_world = World::new();
        ecs_world.insert_resource(FrameDelta(0.0));
        ecs_world.insert_resource(WorldTime::new());
        ecs_world.insert_resource(InputState::default());
        ecs_world.insert_resource(GameState::MainMenu);

        crate::ecs::commands::reset_ecs_world_entities(
            &mut ecs_world,
            launch_config.seed,
            pig_pos,
            sheep_pos,
        );

        let ecs_schedule = Schedule::new();

        Self {
            glfw,
            window,
            events,
            gl,
            renderer,
            world,
            session,
            ecs_world,
            ecs_schedule,
            game_state: GameState::MainMenu,
            launch_config,
            seed_field_state: SeedInputFieldState::default(),
            hud_text,
            last_frame: Instant::now(),
            fps_timer: Instant::now(),
            frame_count: 0,
            panoramic_time: 0.0,
            last_cursor: None,
            viewport_size: (1280.0, 720.0),
            cursor_screen_pos: (640.0, 360.0),
            damage_flash: 0.0,
            debug_overlay_open: false,
            current_fps: 60.0,
            debug_info: DebugOverlayInfo::default(),
        }
    }
}
