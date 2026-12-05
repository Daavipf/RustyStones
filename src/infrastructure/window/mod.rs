pub mod input_handler;
pub mod menu_actions;

use std::time::Instant;

use glam::{IVec3, Mat4, Vec3};
use glfw::{Context, CursorMode, WindowEvent, WindowHint};

use crate::application::game_state::GameState;
use crate::application::launch_config::WorldLaunchConfig;
use crate::application::session::WorldSession;
use crate::application::world_service::WorldService;
use crate::domain::chunk::{CHUNK_DEPTH, CHUNK_WIDTH};
use crate::domain::events::GameEvent;
use crate::domain::ports::InputState;
use crate::domain::ports::WorldAccess;
use crate::domain::raycast::raycast_target;
use crate::domain::raycast::RaycastHit;
use crate::infrastructure::procedural_generator::ProceduralWorldGenerator;
use crate::infrastructure::renderer::{
    AtmosphereParams, DebugOverlayInfo, GlRenderer, UiRenderContext,
};
use crate::infrastructure::ui_menu::{MenuAction, SeedInputFieldState};

use input_handler::{process_window_event, sample_continuous_input, WindowInputContext};
use menu_actions::{
    execute_menu_action, sync_world_meshes_budget, sync_world_meshes_to_gpu, MenuActionContext,
};

/// Estado completo de execução da janela, renderizador e sessão de mundo.
pub struct AppRuntime {
    glfw: glfw::Glfw,
    window: glfw::PWindow,
    events: glfw::GlfwReceiver<(f64, WindowEvent)>,
    gl: glow::Context,
    renderer: GlRenderer,
    world: WorldService<ProceduralWorldGenerator>,
    session: WorldSession,
    game_state: GameState,
    launch_config: WorldLaunchConfig,
    seed_field_state: SeedInputFieldState,
    hud_text: String,
    last_frame: Instant,
    fps_timer: Instant,
    frame_count: u32,
    panoramic_time: f32,
    last_cursor: Option<(f64, f64)>,
    viewport_size: (f32, f32),
    inventory_open: bool,
    cursor_screen_pos: (f32, f32),
    damage_flash: f32,
    debug_overlay_open: bool,
    current_fps: f32,
    debug_info: DebugOverlayInfo,
}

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
        let session = WorldSession::new(
            launch_config.seed,
            spawn_pos,
            pig_pos,
            sheep_pos,
            zombie_pos,
        );

        world.preload_around(session.player.position, 3);
        unsafe {
            sync_world_meshes_to_gpu(&gl, &mut renderer, &mut world, std::iter::empty());
        }

        let hud_text = format!("");

        Self {
            glfw,
            window,
            events,
            gl,
            renderer,
            world,
            session,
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
            inventory_open: false,
            cursor_screen_pos: (640.0, 360.0),
            damage_flash: 0.0,
            debug_overlay_open: false,
            current_fps: 60.0,
            debug_info: DebugOverlayInfo::default(),
        }
    }

    /// Executa o loop principal da aplicação.
    pub fn run(&mut self) {
        while !self.window.should_close() {
            let dt = self.advance_timers();
            let (input, pending_action) = self.poll_events();

            if let Some(action) = pending_action {
                self.apply_menu_action(action);
            }

            if self.game_state == GameState::MainMenu {
                self.seed_field_state.update(dt);
                self.panoramic_time += dt;
            }

            let selected_block = self.tick_gameplay(dt, &input);
            let mvp = self.compute_mvp();
            self.render_frame(mvp, selected_block);
        }
    }

    fn advance_timers(&mut self) -> f32 {
        let now = Instant::now();
        let dt = (now - self.last_frame).as_secs_f32().min(0.05);
        self.last_frame = now;
        self.frame_count += 1;

        let elapsed = now.duration_since(self.fps_timer).as_secs_f32();
        if elapsed >= 0.5 {
            self.current_fps = self.frame_count as f32 / elapsed;
            let wt = &self.session.world_time;
            self.hud_text = format!("{} ({})", wt.formatted_clock(), wt.period().as_str());
            self.frame_count = 0;
            self.fps_timer = now;
        }

        dt
    }

    fn poll_events(&mut self) -> (InputState, Option<MenuAction>) {
        self.glfw.poll_events();

        let mut input = InputState::default();
        let mut pending_menu_action = None;

        let mut ctx = WindowInputContext {
            gl: &self.gl,
            window: &mut self.window,
            game_state: &mut self.game_state,
            session: &mut self.session,
            launch_config: &mut self.launch_config,
            seed_field_state: &mut self.seed_field_state,
            inventory_open: &mut self.inventory_open,
            debug_overlay_open: &mut self.debug_overlay_open,
            viewport_size: &mut self.viewport_size,
            cursor_screen_pos: &mut self.cursor_screen_pos,
            last_cursor: &mut self.last_cursor,
            sync_cursor: sync_cursor_mode,
        };

        for (_, event) in glfw::flush_messages(&self.events) {
            if let Some(action) = process_window_event(event, &mut ctx, &mut input) {
                pending_menu_action = Some(action);
            }
        }

        if self.game_state.should_simulate_gameplay() {
            sample_continuous_input(&self.window, self.inventory_open, &mut input);
        }

        (input, pending_menu_action)
    }

    fn build_debug_overlay_info(&self, block_hit: Option<RaycastHit>) -> DebugOverlayInfo {
        let pos = self.session.player.position;
        let eye = self.session.player.eye_position();
        let look = self.session.player.look_direction();

        let bx = pos.x.floor() as i32;
        let by = pos.y.floor() as i32;
        let bz = pos.z.floor() as i32;

        let eye_bx = eye.x.floor() as i32;
        let eye_by = eye.y.floor() as i32;
        let eye_bz = eye.z.floor() as i32;

        let cx = bx.div_euclid(CHUNK_WIDTH as i32);
        let cz = bz.div_euclid(CHUNK_DEPTH as i32);
        let lx = bx.rem_euclid(CHUNK_WIDTH as i32);
        let lz = bz.rem_euclid(CHUNK_DEPTH as i32);

        let facing = if look.x.abs() > look.z.abs() {
            if look.x > 0.0 {
                "Leste (+X)"
            } else {
                "Oeste (-X)"
            }
        } else if look.z > 0.0 {
            "Sul (+Z)"
        } else {
            "Norte (-Z)"
        };

        let feet_sky = self.world.get_sky_light(bx, by, bz);
        let eye_sky = self.world.get_sky_light(eye_bx, eye_by, eye_bz);
        let wt = &self.session.world_time;
        let global_sky = wt.sky_light_level();
        let effective_sky = ((eye_sky as f32) * (global_sky as f32 / 15.0)).round() as u8;

        let left_lines = vec![
            "Rusty Stones (Pure Rust / OpenGL 3.3)".to_string(),
            format!(
                "{:.0} fps | Estado: {:?}",
                self.current_fps, self.game_state
            ),
            String::new(),
            format!("XYZ: {:.3} / {:.5} / {:.3}", pos.x, pos.y, pos.z),
            format!("Block: {} {} {}", bx, by, bz),
            format!("Chunk: {} {} in {} {}", lx, by, cx, cz),
            format!(
                "Facing: {} ({:.2}, {:.2}, {:.2})",
                facing, look.x, look.y, look.z
            ),
            String::new(),
            format!(
                "Local Light: {} sky (pes: {}, olhos: {})",
                effective_sky, feet_sky, eye_sky
            ),
            format!(
                "Global Sky: {}/15 (Sol: {:.0}%)",
                global_sky,
                wt.sun_intensity() * 100.0
            ),
            format!(
                "Tempo: Dia {} | {} ({}) [tick {}/24000]",
                wt.day_count(),
                wt.formatted_clock(),
                wt.period().as_str(),
                wt.day_ticks()
            ),
        ];

        let mut right_lines = vec![
            format!("Seed: {}", self.launch_config.seed),
            format!(
                "Entidades: {} | Drops: {}",
                self.session.entity_world.entities.len(),
                self.session.drop_world.drops.len()
            ),
            format!(
                "Vida: {:.1}/20 | Fome: {:.1}/20",
                self.session.player.health.current, self.session.player.hunger
            ),
            String::new(),
        ];

        if let Some(hit) = block_hit {
            let hpos = hit.block_pos;
            let block = self.world.get_block(hpos.x, hpos.y, hpos.z);
            let adj = hpos + hit.face_normal;
            let face_sky = self.world.get_sky_light(adj.x, adj.y, adj.z);
            right_lines.push(format!(
                "Targeted Block: {}, {}, {}",
                hpos.x, hpos.y, hpos.z
            ));
            right_lines.push(format!(
                "Block: {} (opacidade: {})",
                block.name(),
                block.light_opacity()
            ));
            right_lines.push(format!("Face Sky Light: {}/15", face_sky));
        } else {
            right_lines.push("Targeted Block: Nenhum".to_string());
        }

        DebugOverlayInfo {
            left_lines,
            right_lines,
        }
    }

    fn apply_menu_action(&mut self, action: MenuAction) {
        let mut ctx = MenuActionContext {
            gl: &self.gl,
            window: &mut self.window,
            renderer: &mut self.renderer,
            world: &mut self.world,
            session: &mut self.session,
            game_state: &mut self.game_state,
            launch_config: &mut self.launch_config,
            seed_field_state: &mut self.seed_field_state,
            inventory_open: &mut self.inventory_open,
            damage_flash: &mut self.damage_flash,
            panoramic_time: &mut self.panoramic_time,
            last_cursor: &mut self.last_cursor,
            sync_cursor: sync_cursor_mode,
        };

        execute_menu_action(action, &mut ctx);
    }

    fn tick_gameplay(&mut self, dt: f32, input: &InputState) -> Option<IVec3> {
        if !self.game_state.should_simulate_gameplay() {
            return None;
        }

        self.damage_flash = (self.damage_flash - dt * 2.5).max(0.0);

        if self.game_state == GameState::Playing {
            self.session
                .world_time
                .update(dt, &mut self.session.game_events);
        }

        let (_, unloaded) = self.world.update_around(self.session.player.position);
        unsafe {
            sync_world_meshes_budget(&self.gl, &mut self.renderer, &mut self.world, unloaded, 2);
        }

        self.session.player.update(
            dt,
            input,
            &self.world,
            &mut self.session.inventory,
            &mut self.session.game_events,
        );
        self.session.entity_world.update(
            dt,
            &mut self.session.player,
            &self.world,
            &self.session.world_time,
            &mut self.session.drop_world,
            &mut self.session.game_events,
        );

        for ev in self.session.game_events.drain() {
            match ev {
                GameEvent::PlayerDamaged { .. } => {
                    self.damage_flash = 1.0;
                }
                GameEvent::PlayerDied { .. } => {
                    self.inventory_open = false;
                    if self.game_state.on_player_died() {
                        sync_cursor_mode(
                            &mut self.window,
                            self.game_state,
                            self.inventory_open,
                            &mut self.last_cursor,
                        );
                    }
                }
                _ => {}
            }
        }

        if self.game_state != GameState::Playing {
            return None;
        }

        let player_center = self.session.player.position + Vec3::new(0.0, 0.9, 0.0);
        self.session
            .drop_world
            .update(dt, player_center, &mut self.session.inventory, &self.world);

        let (block_hit, ray_target) = if !self.inventory_open {
            raycast_target(
                self.session.player.eye_position(),
                self.session.player.look_direction(),
                6.0,
                3.8,
                &self.world,
                &self.session.entity_world.entities,
            )
        } else {
            (None, None)
        };

        if input.primary_action {
            self.session
                .handle_primary_action(&mut self.world, ray_target);
        } else if input.secondary_action {
            if let Some(hit) = block_hit {
                self.session.place_selected_block(&mut self.world, hit);
            }
        }

        if self.debug_overlay_open {
            self.debug_info = self.build_debug_overlay_info(block_hit);
        }

        block_hit.map(|h| h.block_pos)
    }

    fn compute_mvp(&self) -> Mat4 {
        let aspect_ratio = self.viewport_size.0 / self.viewport_size.1.max(1.0);
        if self.game_state.is_panoramic_camera() {
            GlRenderer::panoramic_mvp(
                self.session.spawn_pos,
                self.panoramic_time,
                aspect_ratio,
                70.0_f32.to_radians(),
            )
        } else {
            let target_fov =
                if self.session.player.is_sprinting && self.game_state == GameState::Playing {
                    78.0_f32
                } else {
                    70.0_f32
                };
            let proj = Mat4::perspective_rh_gl(target_fov.to_radians(), aspect_ratio, 0.1, 250.0);
            proj * self.session.player.view_matrix()
        }
    }

    fn render_frame(&mut self, mvp: Mat4, selected_block: Option<IVec3>) {
        let debug_info = if self.debug_overlay_open && self.game_state == GameState::Playing {
            Some(&self.debug_info)
        } else {
            None
        };

        let wt = &self.session.world_time;
        let atmosphere = AtmosphereParams {
            daylight: wt.sun_intensity(),
            sky_color: wt.sky_color(),
            fog_color: wt.fog_color(),
        };

        let ui_context = UiRenderContext {
            game_state: self.game_state,
            inventory: &self.session.inventory,
            inventory_open: self.inventory_open,
            cursor_pos: self.cursor_screen_pos,
            hud_debug_text: &self.hud_text,
            debug_info,
            health: self.session.player.health.current,
            hunger: self.session.player.hunger,
            eat_progress: Some(self.session.player.eat_progress()),
            damage_flash: self.damage_flash,
            launch_config: &self.launch_config,
            seed_field_state: &self.seed_field_state,
        };

        unsafe {
            self.renderer.render(
                &self.gl,
                mvp,
                selected_block,
                self.viewport_size,
                &self.session.drop_world.drops,
                &self.session.entity_world.entities,
                &self.world,
                atmosphere,
                &ui_context,
            );
        }

        self.window.swap_buffers();
    }
}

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

/// Ponto de entrada público acionado por `main.rs`.
pub fn run() {
    let mut runtime = AppRuntime::initialize();
    runtime.run();
}
