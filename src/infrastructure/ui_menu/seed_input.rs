use crate::application::launch_config::WorldLaunchConfig;

/// Estado interativo do campo de texto de Seed no `MainMenu`.
/// Encapsula o foco do input, cursor piscante e delegação para `WorldLaunchConfig`.
#[derive(Debug, Clone)]
pub struct SeedInputFieldState {
    pub is_focused: bool,
    pub cursor_blink_timer: f32,
    pub max_visible_chars: usize,
}

impl Default for SeedInputFieldState {
    fn default() -> Self {
        Self {
            is_focused: true,
            cursor_blink_timer: 0.0,
            max_visible_chars: 20,
        }
    }
}

impl SeedInputFieldState {
    /// Atualiza o temporizador visual do cursor piscante.
    pub fn update(&mut self, dt: f32) {
        self.cursor_blink_timer = (self.cursor_blink_timer + dt) % 1.0;
    }

    /// Indica se o cursor `_` deve estar visível no frame atual.
    #[inline]
    pub fn is_cursor_visible(&self) -> bool {
        self.is_focused && self.cursor_blink_timer < 0.55
    }

    /// Processa entrada de caractere digitado pelo GLFW (`WindowEvent::Char`).
    pub fn on_char_input(&mut self, ch: char, config: &mut WorldLaunchConfig) {
        if !self.is_focused {
            return;
        }
        if config.seed_input.len() < self.max_visible_chars {
            config.push_seed_char(ch);
            self.cursor_blink_timer = 0.0;
        }
    }

    /// Processa tecla `Backspace` para remover o último caractere da seed.
    pub fn on_backspace(&mut self, config: &mut WorldLaunchConfig) {
        if !self.is_focused {
            return;
        }
        config.pop_seed_char();
        self.cursor_blink_timer = 0.0;
    }

    /// Formata o texto exibido dentro da caixa da seed (mostrando placeholder ou cursor).
    pub fn display_text(&self, config: &WorldLaunchConfig) -> String {
        let base = if config.seed_input.is_empty() {
            String::new()
        } else {
            config.seed_input.clone()
        };

        if self.is_cursor_visible() {
            format!("{}_", base)
        } else {
            base
        }
    }
}
