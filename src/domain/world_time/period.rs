use super::{DayPeriod, WorldTime};

impl WorldTime {
    /// Período atual do dia.
    #[inline]
    pub fn period(&self) -> DayPeriod {
        DayPeriod::from_day_ticks(self.day_ticks())
    }
}
