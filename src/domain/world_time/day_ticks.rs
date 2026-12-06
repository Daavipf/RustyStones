use super::{WorldTime, TICKS_PER_DAY};

impl WorldTime {
    /// Ticks dentro do dia atual (`0..24_000`).
    #[inline]
    pub fn day_ticks(&self) -> u64 {
        self.total_ticks % TICKS_PER_DAY
    }
}
