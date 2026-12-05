use super::{MenuAction, MenuButton, SeedInputFieldState, UiRect};

/// Retorna a `MenuAction` do primeiro botão que contém a coordenada `(mx, my)`.
#[inline]
pub fn first_clicked_action(buttons: &[&MenuButton], mx: f32, my: f32) -> Option<MenuAction> {
    buttons
        .iter()
        .find(|button| button.contains(mx, my))
        .map(|button| button.action)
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

        let panel_w = (w * 0.36).clamp(320.0, 520.0);
        let control_h = (h * 0.068).clamp(40.0, 56.0);
        let spacing = (h * 0.024).clamp(12.0, 22.0);

        let title_pos = (cx, (cy - control_h * 3.6).max(48.0));
        let subtitle_pos = (cx, title_pos.1 + 36.0);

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

        seed_state.is_focused = false;
        first_clicked_action(&self.buttons(), mx, my)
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

    #[inline]
    pub fn handle_click(&self, mx: f32, my: f32) -> Option<MenuAction> {
        first_clicked_action(&self.buttons(), mx, my)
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

    #[inline]
    pub fn handle_click(&self, mx: f32, my: f32) -> Option<MenuAction> {
        first_clicked_action(&self.buttons(), mx, my)
    }
}
