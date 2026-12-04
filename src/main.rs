mod application;
mod domain;
mod infrastructure;

use glam::{Mat4, Vec3};
use glfw::{Action, Context, CursorMode, Key, WindowEvent, WindowHint};
use glow::HasContext;
use std::time::Instant;

use application::mesher::build_chunk_mesh;
use application::world_service::WorldService;
use domain::player::Player;
use domain::ports::InputState;
use infrastructure::flat_generator::FlatWorldGenerator;
use infrastructure::renderer::GlRenderer;

fn main() {
    let mut glfw = glfw::init(glfw::fail_on_errors).expect("Falha ao inicializar GLFW");

    glfw.window_hint(WindowHint::ContextVersion(3, 3));
    glfw.window_hint(WindowHint::OpenGlProfile(glfw::OpenGlProfileHint::Core));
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

    // Mundo plano de 5 blocos de profundidade (Y = 0..4), Void abaixo de Y = 0
    let generator = FlatWorldGenerator::new(4);
    let mut world = WorldService::new(generator, 6);
    let mut player = Player::new(Vec3::new(0.5, 5.1, 0.5));

    // Pré-carrega os chunks ao redor do spawn antes da física iniciar
    world.preload_around(player.position, 4);
    for coord in world.take_dirty_chunks() {
        if let Some(chunk) = world.get_chunk(coord) {
            let mesh = build_chunk_mesh(chunk, &world);
            unsafe {
                renderer.upload_chunk_mesh(&gl, coord, &mesh);
            }
        }
    }

    window.set_mouse_button_polling(true);
    if glfw.supports_raw_motion() {
        window.set_raw_mouse_motion(true);
    }

    let mut last_frame = Instant::now();
    let mut fps_timer = Instant::now();
    let mut frame_count = 0u32;
    let mut last_cursor: Option<(f64, f64)> = None;
    let mut aspect_ratio = 1280.0 / 720.0;

    while !window.should_close() {
        let now = Instant::now();
        let dt = (now - last_frame).as_secs_f32().min(0.05);
        last_frame = now;
        frame_count += 1;

        if now.duration_since(fps_timer).as_secs_f32() >= 0.5 {
            let fps = frame_count as f32 / now.duration_since(fps_timer).as_secs_f32();
            window.set_title(&format!(
                "Voxel Craft | FPS: {:.0} | XYZ: {:.1}, {:.1}, {:.1}",
                fps, player.position.x, player.position.y, player.position.z
            ));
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
                WindowEvent::MouseButton(_, Action::Press, _) => {
                    if window.get_cursor_mode() != CursorMode::Disabled {
                        window.set_cursor_mode(CursorMode::Disabled);
                        last_cursor = None;
                    }
                }
                WindowEvent::FramebufferSize(w, h) if h > 0 => {
                    aspect_ratio = w as f32 / h as f32;
                    unsafe {
                        gl.viewport(0, 0, w, h);
                    }
                }
                WindowEvent::CursorPos(xpos, ypos) => {
                    if window.get_cursor_mode() == CursorMode::Disabled {
                        if let Some((lx, ly)) = last_cursor {
                            input.mouse_delta_x += (xpos - lx) as f32;
                            input.mouse_delta_y += (ypos - ly) as f32;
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
                let mesh = build_chunk_mesh(chunk, &world);
                unsafe {
                    renderer.upload_chunk_mesh(&gl, coord, &mesh);
                }
            }
        }

        player.update(dt, &input, &world);

        // FOV dinâmico sutil ao correr (como no Minecraft)
        let target_fov = if player.is_sprinting {
            78.0_f32
        } else {
            70.0_f32
        };
        let proj = Mat4::perspective_rh_gl(target_fov.to_radians(), aspect_ratio, 0.1, 250.0);
        let mvp = proj * player.view_matrix();

        unsafe {
            renderer.render(&gl, mvp);
        }

        window.swap_buffers();
    }
}
