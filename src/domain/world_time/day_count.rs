use super::{WorldTime, TICKS_PER_DAY};

impl WorldTime {
    /// Número do dia atual (iniciando em 1).
    #[inline]
    pub fn day_count(&self) -> u64 {
        (self.total_ticks / TICKS_PER_DAY) + 1
    }
}
