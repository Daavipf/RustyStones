use super::WorldTime;

impl WorldTime {
    /// Inicia o mundo no começo da manhã (tick 1000, equivalente a 07:00).
    pub fn new() -> Self {
        Self {
            total_ticks: 1_000,
            tick_accumulator: 0.0,
        }
    }
}
