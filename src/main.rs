mod application;
mod domain;
mod infrastructure;

use glam::{Mat4, Vec3};
use glow::HasContext;
use std::time::Instant;

use domain::block::BlockId;
use domain::physics::Aabb;
use domain::ports::{InputState, WorldAccess};
use domain::raycast::raycast_voxel;
use glfw::{Action, Context, CursorMode, Key, MouseButton, WindowEvent, WindowHint};

use application::mesher::build_chunk_mesh;
use application::world_service::WorldService;
use domain::player::Player;
use infrastructure::procedural_generator::ProceduralWorldGenerator;
use infrastructure::renderer::GlRenderer;

fn main() {
    let mut glfw = glfw::init(glfw::fail_on_errors).expect("Falha ao inicializar GLFW");

    glfw.window_hint(WindowHint::ContextVersion(3, 3));
    glfw.window_hint(WindowHint::OpenGlProfile(glfw::OpenGlProfileHint::Core));
    #[cfg(not(target_os = "windows"))]
    glfw.window_hint(WindowHint::OpenGlForwardCompat(true));

    let (mut window, events) = glfw
        .create_window(
            1280,
            720,
            "Voxel Craft - Rust Pure",
            glfw::WindowMode::Windowed,
        )
        .expect("Falha ao criar janela");

    window.make_current();
    window.set_key_polling(true);
    window.set_cursor_pos_polling(true);
    window.set_framebuffer_size_polling(true);
    window.set_cursor_mode(CursorMode::Disabled);
    glfw.set_swap_interval(glfw::SwapInterval::Sync(1)); // VSync 60 FPS

    let gl =
        unsafe { glow::Context::from_loader_function(|s| window.get_proc_address(s) as *const _) };
    let mut renderer = unsafe { GlRenderer::new(&gl).expect("Falha ao inicializar OpenGL") };

    let generator = ProceduralWorldGenerator::new(20261204);
    let spawn_y = generator.surface_height_at(0, 0);
    let mut world = WorldService::new(generator, 6);
    let mut player = Player::new(Vec3::new(0.5, spawn_y, 0.5));

    // Pré-carrega os chunks ao redor do spawn antes da física iniciar
    world.preload_around(player.position, 4);
    for coord in world.take_dirty_chunks() {
        if let Some(chunk) = world.get_chunk(coord) {
            let mesh = build_chunk_mesh(chunk, &world, &renderer.atlas);
            unsafe {
                renderer.upload_chunk_mesh(&gl, coord, &mesh);
            }
        }
    }

    let mut hud_text = String::from("FPS: 60 | XYZ: 0.5, 5.1, 0.5");

    window.set_mouse_button_polling(true);
    if glfw.supports_raw_motion() {
        window.set_raw_mouse_motion(true);
    }
    window.set_scroll_polling(true);
    window.set_focus_polling(true);

    // No Windows, Raw Input (WM_INPUT) melhora a precisão da câmera.
    // No Linux/X11, permanece desativado para evitar conflito de pointer warping.
    #[cfg(target_os = "windows")]
    if glfw.supports_raw_motion() {
        window.set_raw_mouse_motion(true);
    }

    let mut last_frame = Instant::now();
    let mut fps_timer = Instant::now();
    let mut frame_count = 0u32;
    let mut last_cursor: Option<(f64, f64)> = None;
    let mut viewport_size = (1280.0_f32, 720.0_f32);
    let hotbar = [
        BlockId::Grass,
        BlockId::Dirt,
        BlockId::Stone,
        BlockId::Sand,
        BlockId::Wood,
        BlockId::Leaves,
        BlockId::Cactus,
    ];
    let mut selected_slot: usize = 0;

    while !window.should_close() {
        let now = Instant::now();
        let dt = (now - last_frame).as_secs_f32().min(0.05);
        last_frame = now;
        frame_count += 1;

        if now.duration_since(fps_timer).as_secs_f32() >= 0.5 {
            let fps = frame_count as f32 / now.duration_since(fps_timer).as_secs_f32();
            hud_text = format!(
                "FPS: {:.0} | XYZ: {:.1}, {:.1}, {:.1}",
                fps, player.position.x, player.position.y, player.position.z
            );
            frame_count = 0;
            fps_timer = now;
        }

        glfw.poll_events();

        let mut input = InputState::default();

        for (_, event) in glfw::flush_messages(&events) {
            match event {
                WindowEvent::Key(Key::Escape, _, Action::Press, _) => {
                    window.set_should_close(true);
                }
                WindowEvent::Key(Key::Tab, _, Action::Press, _) => {
                    let next_mode = if window.get_cursor_mode() == CursorMode::Disabled {
                        CursorMode::Normal
                    } else {
                        CursorMode::Disabled
                    };
                    window.set_cursor_mode(next_mode);
                    last_cursor = None;
                }
                WindowEvent::MouseButton(button, Action::Press, _) => {
                    if window.get_cursor_mode() != CursorMode::Disabled {
                        window.set_cursor_mode(CursorMode::Disabled);
                        last_cursor = None;
                    } else {
                        match button {
                            MouseButton::Button1 => input.primary_action = true,
                            MouseButton::Button2 => input.secondary_action = true,
                            _ => {}
                        }
                    }
                }
                WindowEvent::Key(Key::Num1, _, Action::Press, _) => selected_slot = 0,
                WindowEvent::Key(Key::Num2, _, Action::Press, _) => selected_slot = 1,
                WindowEvent::Key(Key::Num3, _, Action::Press, _) => selected_slot = 2,
                WindowEvent::Key(Key::Num4, _, Action::Press, _) => selected_slot = 3,
                WindowEvent::Key(Key::Num5, _, Action::Press, _) => selected_slot = 4,
                WindowEvent::Key(Key::Num6, _, Action::Press, _) => selected_slot = 5,
                WindowEvent::Key(Key::Num7, _, Action::Press, _) => selected_slot = 6,
                WindowEvent::Scroll(_, yoffset) => {
                    let len = hotbar.len() as isize;
                    let delta = if yoffset > 0.0 { -1 } else { 1 };
                    selected_slot = (selected_slot as isize + delta).rem_euclid(len) as usize;
                }
                WindowEvent::FramebufferSize(w, h) if h > 0 => {
                    viewport_size = (w as f32, h as f32);
                    unsafe {
                        gl.viewport(0, 0, w, h);
                    }
                }
                WindowEvent::Focus(focused) => {
                    last_cursor = None;
                    if !focused && window.get_cursor_mode() == CursorMode::Disabled {
                        window.set_cursor_mode(CursorMode::Normal);
                    }
                }
                WindowEvent::CursorPos(xpos, ypos) => {
                    if window.get_cursor_mode() == CursorMode::Disabled {
                        if let Some((lx, ly)) = last_cursor {
                            let dx = (xpos - lx) as f32;
                            let dy = (ypos - ly) as f32;

                            // Ignora saltos sintéticos de reposicionamento (warp) do X11
                            if dx.abs() < 350.0 && dy.abs() < 350.0 {
                                input.mouse_delta_x += dx;
                                input.mouse_delta_y += dy;
                            }
                        }
                        last_cursor = Some((xpos, ypos));
                    }
                }
                _ => {}
            }
        }

        // Leitura contínua do teclado (padrão Minecraft)
        if window.get_key(Key::W) == Action::Press {
            input.forward += 1.0;
        }
        if window.get_key(Key::S) == Action::Press {
            input.forward -= 1.0;
        }
        if window.get_key(Key::D) == Action::Press {
            input.right += 1.0;
        }
        if window.get_key(Key::A) == Action::Press {
            input.right -= 1.0;
        }
        input.jump = window.get_key(Key::Space) == Action::Press;
        input.sneak = window.get_key(Key::LeftShift) == Action::Press;
        input.sprint = window.get_key(Key::LeftControl) == Action::Press;

        // Atualização de mundo e física
        let (_, unloaded) = world.update_around(player.position);
        for coord in unloaded {
            unsafe {
                renderer.remove_chunk_mesh(&gl, coord);
            }
        }

        for coord in world.take_dirty_chunks() {
            if let Some(chunk) = world.get_chunk(coord) {
                let mesh = build_chunk_mesh(chunk, &world, &renderer.atlas);
                unsafe {
                    renderer.upload_chunk_mesh(&gl, coord, &mesh);
                }
            }
        }

        player.update(dt, &input, &world);

        // Raycasting DDA com alcance de 6.0 blocos (padrão Minecraft)
        let hit = raycast_voxel(player.eye_position(), player.look_direction(), 6.0, &world);

        if let Some(hit) = hit {
            if input.primary_action {
                world.set_block(
                    hit.block_pos.x,
                    hit.block_pos.y,
                    hit.block_pos.z,
                    BlockId::Air,
                );
            } else if input.secondary_action {
                let target = hit.block_pos + hit.face_normal;
                let block_aabb = Aabb {
                    min: target.as_vec3(),
                    max: target.as_vec3() + Vec3::ONE,
                };
                let player_aabb = player.current_aabb();
                let overlaps_player = player_aabb.min.x < block_aabb.max.x
                    && player_aabb.max.x > block_aabb.min.x
                    && player_aabb.min.y < block_aabb.max.y
                    && player_aabb.max.y > block_aabb.min.y
                    && player_aabb.min.z < block_aabb.max.z
                    && player_aabb.max.z > block_aabb.min.z;

                if !overlaps_player {
                    world.set_block(target.x, target.y, target.z, hotbar[selected_slot]);
                }
            }
        }

        // FOV dinâmico sutil ao correr (como no Minecraft)
        let target_fov = if player.is_sprinting {
            78.0_f32
        } else {
            70.0_f32
        };
        let aspect_ratio = viewport_size.0 / viewport_size.1;
        let proj = Mat4::perspective_rh_gl(target_fov.to_radians(), aspect_ratio, 0.1, 250.0);
        let mvp = proj * player.view_matrix();

        unsafe {
            renderer.render(
                &gl,
                mvp,
                hit.map(|h| h.block_pos),
                viewport_size,
                &hotbar,
                selected_slot,
                &hud_text,
            );
        }
        window.swap_buffers();
    }
}
