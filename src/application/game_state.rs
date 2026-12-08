use crate::domain::workstation::WorkstationKind;

/// Representa os quatro estados explícitos da máquina de estados da aplicação.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum GameState {
    MainMenu,
    Playing,
    Paused,
    GameOver,
}

impl Default for GameState {
    fn default() -> Self {
        Self::MainMenu
    }
}

/// Eventos de controle de fluxo processados pela máquina de estados da aplicação.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StateTransitionEvent {
    /// Confirmação de geração/início de mundo a partir do menu principal.
    StartWorld,
    /// Pressionamento da tecla ESC durante o jogo ou pausa.
    TogglePause,
    /// Disparo do evento de domínio `GameEvent::PlayerDied`.
    PlayerDied,
    /// Clique no botão "Renascer" na tela de Game Over.
    Respawn,
    /// Clique no botão de retorno ao menu principal (a partir de Paused ou GameOver).
    ReturnToMainMenu,
}

impl GameState {
    /// Aplica uma transição explícita de estado e retorna `true` se houve mudança.
    pub fn transition(&mut self, event: StateTransitionEvent) -> bool {
        let next_state = match (*self, event) {
            (GameState::MainMenu, StateTransitionEvent::StartWorld) => GameState::Playing,
            (GameState::Playing, StateTransitionEvent::TogglePause) => GameState::Paused,
            (GameState::Paused, StateTransitionEvent::TogglePause) => GameState::Playing,
            (GameState::Playing, StateTransitionEvent::PlayerDied) => GameState::GameOver,
            (GameState::GameOver, StateTransitionEvent::Respawn) => GameState::Playing,
            (GameState::Paused, StateTransitionEvent::ReturnToMainMenu)
            | (GameState::GameOver, StateTransitionEvent::ReturnToMainMenu) => GameState::MainMenu,
            _ => return false,
        };

        *self = next_state;
        true
    }

    /// Atalho semântico para `MainMenu -> Playing`.
    pub fn start_world(&mut self) -> bool {
        self.transition(StateTransitionEvent::StartWorld)
    }

    /// Atalho semântico para alternar `Playing <-> Paused` (tecla ESC).
    pub fn toggle_pause(&mut self) -> bool {
        self.transition(StateTransitionEvent::TogglePause)
    }

    /// Atalho semântico para `Playing -> GameOver`.
    pub fn on_player_died(&mut self) -> bool {
        self.transition(StateTransitionEvent::PlayerDied)
    }

    /// Atalho semântico para `GameOver -> Playing`.
    pub fn respawn(&mut self) -> bool {
        self.transition(StateTransitionEvent::Respawn)
    }

    /// Atalho semântico para `Paused | GameOver -> MainMenu`.
    pub fn return_to_main_menu(&mut self) -> bool {
        self.transition(StateTransitionEvent::ReturnToMainMenu)
    }

    /// Indica se o mundo deve ser atualizado no frame atual:
    /// - `Playing`: simulação completa (física, chunks, drops, eventos).
    /// - `MainMenu`: ativo para streaming/rotação panorâmica passiva da câmera de fundo.
    /// - `Paused` / `GameOver`: `false` (congela o `dt` da simulação).
    #[inline]
    pub fn should_tick_world(&self) -> bool {
        matches!(self, GameState::Playing | GameState::MainMenu)
    }

    /// Indica se a física do jogador, gravidade, combate, fome e drops devem rodar.
    #[inline]
    pub fn should_simulate_gameplay(&self) -> bool {
        matches!(self, GameState::Playing)
    }

    /// Indica se a câmera está em modo panorâmico orbital passivo (`MainMenu`).
    #[inline]
    pub fn is_panoramic_camera(&self) -> bool {
        matches!(self, GameState::MainMenu)
    }

    /// Determina se o cursor deve estar travado/oculto (`CursorMode::Disabled`)
    /// ou visível para interação com botões (`CursorMode::Normal`).
    ///
    /// Nota: na camada de infraestrutura, se o inventário estiver aberto durante
    /// `Playing`, o cursor também deve permanecer livre.
    #[inline]
    pub fn requires_captured_cursor(&self) -> bool {
        matches!(self, GameState::Playing)
    }

    /// Indica se os elementos de HUD de gameplay (mira, hotbar, corações, fome,
    /// wireframe de seleção) devem ser desenhados.
    #[inline]
    pub fn should_render_gameplay_hud(&self) -> bool {
        matches!(self, GameState::Playing)
    }
}

/// Representa o overlay modal ativo durante o gameplay, impedindo estados inválidos
/// (como inventário e bancada abertos simultaneamente).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ActiveUiOverlay {
    None,
    PlayerInventory,
    Workstation(WorkstationKind),
}

impl Default for ActiveUiOverlay {
    fn default() -> Self {
        Self::None
    }
}

impl ActiveUiOverlay {
    #[inline]
    pub const fn is_open(self) -> bool {
        !matches!(self, Self::None)
    }

    #[inline]
    pub const fn workstation_kind(self) -> Option<WorkstationKind> {
        match self {
            Self::None => None,
            Self::PlayerInventory => Some(WorkstationKind::PlayerInventory2x2),
            Self::Workstation(kind) => Some(kind),
        }
    }
}
