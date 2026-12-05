use std::collections::hash_map::DefaultHasher;
use std::hash::{Hash, Hasher};
use std::time::{SystemTime, UNIX_EPOCH};

/// Seed padrão utilizada quando nenhuma entrada é fornecida e o parse falha.
pub const DEFAULT_WORLD_SEED: u64 = 42;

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
