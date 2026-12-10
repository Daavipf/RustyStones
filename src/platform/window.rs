use glfw::{
    Action, Context, CursorMode, Glfw, GlfwReceiver, Key, MouseButton, PWindow, WindowEvent,
    WindowHint,
};
use std::collections::HashSet;

pub struct PlatformWindow {
    pub glfw: Glfw,
    pub window: PWindow,
    pub events: GlfwReceiver<(f64, WindowEvent)>,
}

impl PlatformWindow {
    pub fn new(width: u32, height: u32, title: &str) -> Self {
        let mut glfw = glfw::init(glfw::fail_on_errors).expect("Failed to init GLFW");
        glfw.window_hint(WindowHint::ContextVersion(3, 3));
        glfw.window_hint(WindowHint::OpenGlProfile(glfw::OpenGlProfileHint::Core));
        glfw.window_hint(WindowHint::OpenGlForwardCompat(true));

        let (mut window, events) = glfw
            .create_window(width, height, title, glfw::WindowMode::Windowed)
            .expect("Failed to create GLFW window");

        window.make_current();
        window.set_key_polling(true);
        window.set_mouse_button_polling(true);
        window.set_cursor_pos_polling(true);
        window.set_scroll_polling(true);
        window.set_framebuffer_size_polling(true);
        window.set_cursor_mode(CursorMode::Disabled);
        glfw.set_swap_interval(glfw::SwapInterval::None);

        gl::load_with(|s| window.get_proc_address(s) as *const _);

        unsafe {
            gl::Enable(gl::DEPTH_TEST);
            gl::Enable(gl::CULL_FACE);
            gl::CullFace(gl::BACK);
            gl::FrontFace(gl::CCW);
        }

        Self {
            glfw,
            window,
            events,
        }
    }
}

#[derive(Default)]
pub struct InputState {
    pub keys_down: HashSet<Key>,
    pub keys_just_pressed: HashSet<Key>,
    pub mouse_buttons_down: HashSet<MouseButton>,
    pub mouse_buttons_just_pressed: HashSet<MouseButton>,
    pub mouse_delta: (f32, f32),
    pub scroll_delta: (f32, f32),
    pub cursor_pos: (f32, f32),
    pub last_cursor: Option<(f64, f64)>,
    pub framebuffer_size: (i32, i32),
    pub should_close: bool,
}

impl InputState {
    pub fn new(width: i32, height: i32) -> Self {
        Self {
            framebuffer_size: (width, height),
            cursor_pos: (width as f32 * 0.5, height as f32 * 0.5),
            ..Default::default()
        }
    }

    pub fn is_key_down(&self, key: Key) -> bool {
        self.keys_down.contains(&key)
    }

    pub fn is_key_just_pressed(&self, key: Key) -> bool {
        self.keys_just_pressed.contains(&key)
    }

    pub fn is_mouse_down(&self, button: MouseButton) -> bool {
        self.mouse_buttons_down.contains(&button)
    }

    pub fn is_mouse_just_pressed(&self, button: MouseButton) -> bool {
        self.mouse_buttons_just_pressed.contains(&button)
    }

    pub fn process_event(&mut self, event: WindowEvent, window: &mut PWindow) {
        match event {
            WindowEvent::Key(Key::Escape, _, Action::Press, _) => {
                if self.keys_down.insert(Key::Escape) {
                    self.keys_just_pressed.insert(Key::Escape);
                }
                // Só fecha a janela se o cursor estiver capturado (nenhuma UI modal aberta)
                if window.get_cursor_mode() == CursorMode::Disabled {
                    self.should_close = true;
                    window.set_should_close(true);
                }
            }
            WindowEvent::Key(key, _, Action::Press, _) => {
                if self.keys_down.insert(key) {
                    self.keys_just_pressed.insert(key);
                }
            }
            WindowEvent::Key(key, _, Action::Release, _) => {
                self.keys_down.remove(&key);
            }
            WindowEvent::MouseButton(btn, Action::Press, _) => {
                if self.mouse_buttons_down.insert(btn) {
                    self.mouse_buttons_just_pressed.insert(btn);
                }
            }
            WindowEvent::MouseButton(btn, Action::Release, _) => {
                self.mouse_buttons_down.remove(&btn);
            }
            WindowEvent::CursorPos(x, y) => {
                if let Some((lx, ly)) = self.last_cursor {
                    self.mouse_delta.0 += (x - lx) as f32;
                    self.mouse_delta.1 += (y - ly) as f32;
                }
                self.last_cursor = Some((x, y));
                self.cursor_pos = (x as f32, y as f32);
            }
            WindowEvent::Scroll(sx, sy) => {
                self.scroll_delta.0 += sx as f32;
                self.scroll_delta.1 += sy as f32;
            }
            WindowEvent::FramebufferSize(w, h) => {
                self.framebuffer_size = (w.max(1), h.max(1));
                unsafe { gl::Viewport(0, 0, w, h) };
            }
            _ => {}
        }
    }
}

pub struct Time {
    pub delta: f32,
    pub last_frame: f64,
    pub fps_timer: f32,
    pub frame_count: u32,
    pub fps: f32,
}

impl Time {
    pub fn new(now: f64) -> Self {
        Self {
            delta: 0.016,
            last_frame: now,
            fps_timer: 0.0,
            frame_count: 0,
            fps: 60.0,
        }
    }
}
