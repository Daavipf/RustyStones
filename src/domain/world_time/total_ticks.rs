use super::{WorldTime, TICKS_PER_SECOND};

impl WorldTime {
    /// Ticks totais desde o início do mundo.
    #[inline]
    pub fn total_ticks(&self) -> u64 {
        self.total_ticks
    }

    /// Tempo contínuo decorrido em segundos (inclui fração de tick para animações suaves).
    #[inline]
    pub fn continuous_seconds(&self) -> f64 {
        ((self.total_ticks as f64) + self.tick_accumulator) / TICKS_PER_SECOND
    }
}
