use super::{WorldTime, TICKS_PER_DAY};

impl WorldTime {
    /// Progresso normalizado do dia (`0.0..1.0`), incluindo fração de tick para suavidade visual.
    #[inline]
    pub fn day_progress(&self) -> f32 {
        let exact_ticks = (self.day_ticks() as f64) + self.tick_accumulator;
        (exact_ticks / (TICKS_PER_DAY as f64)) as f32
    }
}
