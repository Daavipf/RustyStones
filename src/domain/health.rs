#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DamageSource {
    Fall,
    Void,
    Starvation,
    BlockContact,
    EntityAttack,
}

#[derive(Debug, Clone)]
pub struct Health {
    pub current: f32,
    pub max: f32,
    pub invulnerability_timer: f32,
    pub invulnerability_duration: f32,
}

impl Health {
    pub fn new(max: f32) -> Self {
        Self {
            current: max,
            max,
            invulnerability_timer: 0.0,
            invulnerability_duration: 0.5, // 0.5s de frames de invulnerabilidade padrão
        }
    }

    #[inline]
    pub fn is_dead(&self) -> bool {
        self.current <= 0.0
    }

    #[inline]
    pub fn is_invulnerable(&self) -> bool {
        self.invulnerability_timer > 0.0
    }

    pub fn tick(&mut self, dt: f32) {
        if self.invulnerability_timer > 0.0 {
            self.invulnerability_timer = (self.invulnerability_timer - dt).max(0.0);
        }
    }

    /// Aplica dano respeitando invulnerabilidade (exceto Void/Starvation que ignoram cooldown padrão ou usam timer próprio).
    /// Retorna o dano efetivamente aplicado (> 0.0 se houve dano).
    pub fn damage(&mut self, amount: f32, source: DamageSource) -> f32 {
        if amount <= 0.0 || self.is_dead() {
            return 0.0;
        }

        let bypass_iframes = matches!(source, DamageSource::Void | DamageSource::Starvation);
        if !bypass_iframes && self.is_invulnerable() {
            return 0.0;
        }

        let prev = self.current;
        self.current = (self.current - amount).max(0.0);
        if !bypass_iframes {
            self.invulnerability_timer = self.invulnerability_duration;
        }
        prev - self.current
    }

    /// Restaura vida até o limite máximo. Retorna a quantidade curada.
    pub fn heal(&mut self, amount: f32) -> f32 {
        if amount <= 0.0 || self.is_dead() {
            return 0.0;
        }
        let prev = self.current;
        self.current = (self.current + amount).min(self.max);
        self.current - prev
    }

    pub fn reset(&mut self) {
        self.current = self.max;
        self.invulnerability_timer = 0.0;
    }
}
