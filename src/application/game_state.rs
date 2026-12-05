use std::collections::hash_map::DefaultHasher;
use std::hash::{Hash, Hasher};
use std::time::{SystemTime, UNIX_EPOCH};

/// Seed padrão utilizada quando nenhuma entrada é fornecida e o parse falha.
pub const DEFAULT_WORLD_SEED: u64 = 42;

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

/// Armazena a configuração de inicialização de um novo mundo a partir do `MainMenu`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WorldLaunchConfig {
    /// Semente numérica efetiva passada ao `ProceduralWorldGenerator`.
    pub seed: u64,
    /// Texto bruto digitado pelo usuário no campo de seed da interface.
    pub seed_input: String,
}

impl Default for WorldLaunchConfig {
    fn default() -> Self {
        Self::new(DEFAULT_WORLD_SEED)
    }
}

impl WorldLaunchConfig {
    /// Cria uma nova configuração inicializada com uma seed numérica específica.
    pub fn new(seed: u64) -> Self {
        Self {
            seed,
            seed_input: seed.to_string(),
        }
    }

    /// Cria uma nova configuração com uma seed gerada a partir do relógio do sistema.
    pub fn with_random_seed() -> Self {
        let mut config = Self::default();
        config.randomize_seed();
        config
    }

    /// Atualiza `seed_input` (ex: digitação no menu) e recalcula `seed` deterministicamente.
    pub fn set_seed_input(&mut self, input: impl Into<String>) {
        self.seed_input = input.into();
        self.seed = Self::parse_seed_str(&self.seed_input);
    }

    /// Anexa um caractere alfanumérico ou sinal ao campo de seed e atualiza `seed`.
    pub fn push_seed_char(&mut self, ch: char) {
        if self.seed_input.len() >= 20 {
            return;
        }
        if ch.is_ascii_alphanumeric() || ch == '-' || ch == '_' {
            self.seed_input.push(ch);
            self.seed = Self::parse_seed_str(&self.seed_input);
        }
    }

    /// Remove o último caractere do campo de seed e recalcula `seed`.
    pub fn pop_seed_char(&mut self) {
        self.seed_input.pop();
        self.seed = Self::parse_seed_str(&self.seed_input);
    }

    /// Gera uma nova seed pseudoaleatória sem dependências externas e sincroniza o texto.
    pub fn randomize_seed(&mut self) -> u64 {
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|d| d.as_nanos() as u64)
            .unwrap_or(DEFAULT_WORLD_SEED);

        // Mistura de bits SplitMix64 para boa dispersão visual e de terreno
        let mut z = nanos.wrapping_add(0x9E37_79B9_7F4A_7C15);
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        let generated = z ^ (z >> 31);

        self.seed = generated;
        self.seed_input = generated.to_string();
        generated
    }

    /// Converte uma string digitada em `u64`:
    /// - Vazia: retorna `DEFAULT_WORLD_SEED`
    /// - Numérica (`u64` ou `i64`): usa o valor diretamente
    /// - Texto livre (ex: "UFCG"): aplica hash determinístico
    pub fn parse_seed_str(raw: &str) -> u64 {
        let trimmed = raw.trim();
        if trimmed.is_empty() {
            return DEFAULT_WORLD_SEED;
        }
        if let Ok(parsed_u64) = trimmed.parse::<u64>() {
            return parsed_u64;
        }
        if let Ok(parsed_i64) = trimmed.parse::<i64>() {
            return parsed_i64 as u64;
        }

        let mut hasher = DefaultHasher::new();
        trimmed.hash(&mut hasher);
        hasher.finish()
    }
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_valid_state_transitions() {
        let mut state = GameState::default();
        assert_eq!(state, GameState::MainMenu);
        assert!(!state.requires_captured_cursor());
        assert!(state.should_tick_world());
        assert!(!state.should_simulate_gameplay());

        // MainMenu -> Playing
        assert!(state.start_world());
        assert_eq!(state, GameState::Playing);
        assert!(state.requires_captured_cursor());
        assert!(state.should_tick_world());
        assert!(state.should_simulate_gameplay());

        // Playing <-> Paused
        assert!(state.toggle_pause());
        assert_eq!(state, GameState::Paused);
        assert!(!state.requires_captured_cursor());
        assert!(!state.should_tick_world());

        assert!(state.toggle_pause());
        assert_eq!(state, GameState::Playing);

        // Playing -> GameOver -> Playing
        assert!(state.on_player_died());
        assert_eq!(state, GameState::GameOver);
        assert!(!state.requires_captured_cursor());
        assert!(!state.should_tick_world());

        assert!(state.respawn());
        assert_eq!(state, GameState::Playing);

        // Playing -> Paused -> MainMenu
        assert!(state.toggle_pause());
        assert!(state.return_to_main_menu());
        assert_eq!(state, GameState::MainMenu);
    }

    #[test]
    fn test_invalid_transitions_are_ignored() {
        let mut state = GameState::MainMenu;
        assert!(!state.toggle_pause());
        assert!(!state.on_player_died());
        assert!(!state.respawn());
        assert_eq!(state, GameState::MainMenu);
    }

    #[test]
    fn test_world_launch_config_seed_parsing() {
        let mut config = WorldLaunchConfig::default();
        assert_eq!(config.seed, DEFAULT_WORLD_SEED);

        config.set_seed_input("123456");
        assert_eq!(config.seed, 123456);

        config.set_seed_input("   ");
        assert_eq!(config.seed, DEFAULT_WORLD_SEED);

        config.set_seed_input("campina_grande");
        let hash_a = config.seed;
        config.set_seed_input("campina_grande");
        assert_eq!(config.seed, hash_a);
        assert_ne!(hash_a, DEFAULT_WORLD_SEED);
    }
}
