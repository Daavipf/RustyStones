use super::WorldTime;

impl WorldTime {
    /// Ticks totais desde o início do mundo.
    #[inline]
    pub fn total_ticks(&self) -> u64 {
        self.total_ticks
    }
}
