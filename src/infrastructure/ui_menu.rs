use crate::application::game_state::WorldLaunchConfig;

/// Ações de interface emitidas pelos cliques de mouse nos layouts de menu.
/// Mantém o `GlRenderer` desacoplado de regras de transição ou de mundo.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MenuAction {
    StartWorld,
    RandomizeSeed,
    ResumeGame,
    RespawnPlayer,
    QuitToMenu,
    ExitApp,
}

/// Caixa delimitadora 2D em coordenadas de tela (origem no canto superior esquerdo, em pixels).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct UiRect {
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
}

impl UiRect {
    #[inline]
    pub const fn new(x: f32, y: f32, w: f32, h: f32) -> Self {
        Self { x, y, w, h }
    }

    /// Hit-test idêntico ao utilizado no `InventoryLayout` para evitar
    /// dessincronização entre renderização e cliques de mouse.
    #[inline]
    pub fn contains(&self, mx: f32, my: f32) -> bool {
        mx >= self.x && mx <= self.x + self.w && my >= self.y && my <= self.y + self.h
    }

    #[inline]
    pub fn center(&self) -> (f32, f32) {
        (self.x + self.w * 0.5, self.y + self.h * 0.5)
    }
}

/// Representa um botão interativo nos menus da interface.
#[derive(Debug, Clone, PartialEq)]
pub struct MenuButton {
    pub rect: UiRect,
    pub label: &'static str,
    pub action: MenuAction,
}

impl MenuButton {
    #[inline]
    pub const fn new(rect: UiRect, label: &'static str, action: MenuAction) -> Self {
        Self {
            rect,
            label,
            action,
        }
    }

    #[inline]
    pub fn contains(&self, mx: f32, my: f32) -> bool {
        self.rect.contains(mx, my)
    }
}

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

/// Layout proporcional do Menu Principal (`GameState::MainMenu`).
#[derive(Debug, Clone)]
pub struct MainMenuLayout {
    pub title_pos: (f32, f32),
    pub subtitle_pos: (f32, f32),
    pub seed_label_pos: (f32, f32),
    pub seed_input_rect: UiRect,
    pub seed_hint_pos: (f32, f32),
    pub randomize_button: MenuButton,
    pub play_button: MenuButton,
    pub exit_button: MenuButton,
}

impl MainMenuLayout {
    /// Calcula todas as caixas delimitadoras centralizadas proporcionalmente à viewport.
    pub fn compute(viewport_width: f32, viewport_height: f32) -> Self {
        let w = viewport_width.max(320.0);
        let h = viewport_height.max(240.0);
        let cx = w * 0.5;
        let cy = h * 0.5;

        // Largura base responsiva limitada para telas ultrawide ou pequenas
        let panel_w = (w * 0.36).clamp(320.0, 520.0);
        let control_h = (h * 0.068).clamp(40.0, 56.0);
        let spacing = (h * 0.024).clamp(12.0, 22.0);

        let title_pos = (cx, (cy - control_h * 3.6).max(48.0));
        let subtitle_pos = (cx, title_pos.1 + 36.0);

        // Linha do campo de Seed + botão de aleatorizar ("RND")
        let seed_row_y = cy - control_h * 1.1;
        let rnd_btn_w = (control_h * 1.35).clamp(52.0, 76.0);
        let gap = 8.0;
        let input_w = panel_w - rnd_btn_w - gap;
        let row_left = cx - panel_w * 0.5;

        let seed_label_pos = (row_left, seed_row_y - 22.0);
        let seed_input_rect = UiRect::new(row_left, seed_row_y, input_w, control_h);
        let randomize_rect =
            UiRect::new(row_left + input_w + gap, seed_row_y, rnd_btn_w, control_h);
        let seed_hint_pos = (row_left, seed_row_y + control_h + 8.0);

        // Botões principais empilhados
        let play_y = seed_row_y + control_h + spacing + 24.0;
        let play_rect = UiRect::new(row_left, play_y, panel_w, control_h);

        let exit_y = play_y + control_h + spacing;
        let exit_rect = UiRect::new(row_left, exit_y, panel_w, control_h);

        Self {
            title_pos,
            subtitle_pos,
            seed_label_pos,
            seed_input_rect,
            seed_hint_pos,
            randomize_button: MenuButton::new(randomize_rect, "RND", MenuAction::RandomizeSeed),
            play_button: MenuButton::new(play_rect, "JOGAR MUNDO", MenuAction::StartWorld),
            exit_button: MenuButton::new(exit_rect, "SAIR", MenuAction::ExitApp),
        }
    }

    /// Retorna todos os botões clicáveis deste layout para iteração de renderização e hover.
    #[inline]
    pub fn buttons(&self) -> [&MenuButton; 3] {
        [&self.randomize_button, &self.play_button, &self.exit_button]
    }

    /// Processa um clique esquerdo do mouse na coordenada `(mx, my)`, atualizando o foco
    /// da caixa de seed e retornando a `MenuAction` correspondente caso um botão seja atingido.
    pub fn handle_click(
        &self,
        mx: f32,
        my: f32,
        seed_state: &mut SeedInputFieldState,
    ) -> Option<MenuAction> {
        if self.seed_input_rect.contains(mx, my) {
            seed_state.is_focused = true;
            seed_state.cursor_blink_timer = 0.0;
            return None;
        }

        // Qualquer clique fora do input retira o foco de digitação
        seed_state.is_focused = false;

        for button in self.buttons() {
            if button.contains(mx, my) {
                return Some(button.action);
            }
        }

        None
    }
}

/// Layout proporcional do Menu de Pausa (`GameState::Paused`).
#[derive(Debug, Clone)]
pub struct PauseMenuLayout {
    pub title_pos: (f32, f32),
    pub resume_button: MenuButton,
    pub quit_to_menu_button: MenuButton,
}

impl PauseMenuLayout {
    pub fn compute(viewport_width: f32, viewport_height: f32) -> Self {
        let w = viewport_width.max(320.0);
        let h = viewport_height.max(240.0);
        let cx = w * 0.5;
        let cy = h * 0.5;

        let button_w = (w * 0.34).clamp(280.0, 460.0);
        let button_h = (h * 0.068).clamp(40.0, 56.0);
        let spacing = (h * 0.026).clamp(14.0, 24.0);
        let left = cx - button_w * 0.5;

        let title_pos = (cx, cy - button_h * 2.1);
        let resume_y = cy - button_h * 0.6;
        let quit_y = resume_y + button_h + spacing;

        Self {
            title_pos,
            resume_button: MenuButton::new(
                UiRect::new(left, resume_y, button_w, button_h),
                "CONTINUAR",
                MenuAction::ResumeGame,
            ),
            quit_to_menu_button: MenuButton::new(
                UiRect::new(left, quit_y, button_w, button_h),
                "SALVAR E SAIR",
                MenuAction::QuitToMenu,
            ),
        }
    }

    #[inline]
    pub fn buttons(&self) -> [&MenuButton; 2] {
        [&self.resume_button, &self.quit_to_menu_button]
    }

    pub fn handle_click(&self, mx: f32, my: f32) -> Option<MenuAction> {
        for button in self.buttons() {
            if button.contains(mx, my) {
                return Some(button.action);
            }
        }
        None
    }
}

/// Layout proporcional da Tela de Morte (`GameState::GameOver`).
#[derive(Debug, Clone)]
pub struct GameOverLayout {
    pub title_pos: (f32, f32),
    pub subtitle_pos: (f32, f32),
    pub respawn_button: MenuButton,
    pub main_menu_button: MenuButton,
}

impl GameOverLayout {
    pub fn compute(viewport_width: f32, viewport_height: f32) -> Self {
        let w = viewport_width.max(320.0);
        let h = viewport_height.max(240.0);
        let cx = w * 0.5;
        let cy = h * 0.5;

        let button_w = (w * 0.34).clamp(280.0, 460.0);
        let button_h = (h * 0.068).clamp(40.0, 56.0);
        let spacing = (h * 0.026).clamp(14.0, 24.0);
        let left = cx - button_w * 0.5;

        let title_pos = (cx, cy - button_h * 2.4);
        let subtitle_pos = (cx, title_pos.1 + 36.0);
        let respawn_y = cy - button_h * 0.4;
        let menu_y = respawn_y + button_h + spacing;

        Self {
            title_pos,
            subtitle_pos,
            respawn_button: MenuButton::new(
                UiRect::new(left, respawn_y, button_w, button_h),
                "RENASCER",
                MenuAction::RespawnPlayer,
            ),
            main_menu_button: MenuButton::new(
                UiRect::new(left, menu_y, button_w, button_h),
                "MENU PRINCIPAL",
                MenuAction::QuitToMenu,
            ),
        }
    }

    #[inline]
    pub fn buttons(&self) -> [&MenuButton; 2] {
        [&self.respawn_button, &self.main_menu_button]
    }

    pub fn handle_click(&self, mx: f32, my: f32) -> Option<MenuAction> {
        for button in self.buttons() {
            if button.contains(mx, my) {
                return Some(button.action);
            }
        }
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::application::game_state::DEFAULT_WORLD_SEED;

    #[test]
    fn test_main_menu_hit_tests_and_seed_focus() {
        let layout = MainMenuLayout::compute(1280.0, 720.0);
        let mut seed_state = SeedInputFieldState {
            is_focused: false,
            ..Default::default()
        };

        // Clique dentro do campo de seed deve focar o input e não emitir MenuAction
        let (sx, sy) = layout.seed_input_rect.center();
        assert_eq!(layout.handle_click(sx, sy, &mut seed_state), None);
        assert!(seed_state.is_focused);

        // Clique no botão Jogar Mundo retira foco e emite StartWorld
        let (px, py) = layout.play_button.rect.center();
        assert_eq!(
            layout.handle_click(px, py, &mut seed_state),
            Some(MenuAction::StartWorld)
        );
        assert!(!seed_state.is_focused);

        // Clique no botão Randomize emite RandomizeSeed
        let (rx, ry) = layout.randomize_button.rect.center();
        assert_eq!(
            layout.handle_click(rx, ry, &mut seed_state),
            Some(MenuAction::RandomizeSeed)
        );
    }

    #[test]
    fn test_seed_input_field_editing() {
        let mut config = WorldLaunchConfig::new(100);
        let mut seed_state = SeedInputFieldState::default();

        // Apagar "100" deixa vazio -> retorna DEFAULT_WORLD_SEED
        seed_state.on_backspace(&mut config);
        seed_state.on_backspace(&mut config);
        seed_state.on_backspace(&mut config);
        assert_eq!(config.seed_input, "");
        assert_eq!(config.seed, DEFAULT_WORLD_SEED);

        // Digitar texto livre aplica hash determinístico
        for ch in "ufcg".chars() {
            seed_state.on_char_input(ch, &mut config);
        }
        assert_eq!(config.seed_input, "ufcg");
        assert_eq!(config.seed, WorldLaunchConfig::parse_seed_str("ufcg"));
    }

    #[test]
    fn test_pause_and_game_over_layouts() {
        let pause = PauseMenuLayout::compute(1920.0, 1080.0);
        let (rx, ry) = pause.resume_button.rect.center();
        assert_eq!(pause.handle_click(rx, ry), Some(MenuAction::ResumeGame));

        let game_over = GameOverLayout::compute(1920.0, 1080.0);
        let (gx, gy) = game_over.respawn_button.rect.center();
        assert_eq!(
            game_over.handle_click(gx, gy),
            Some(MenuAction::RespawnPlayer)
        );
    }
}
