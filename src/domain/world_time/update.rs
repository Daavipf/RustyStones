use super::{DayPeriod, WorldTime, TICKS_PER_SECOND};
use crate::domain::events::{EventBus, GameEvent};

impl WorldTime {
    /// Avança o tempo em `dt` segundos e emite eventos caso o período do dia mude.
    pub fn update(&mut self, dt: f32, events: &mut EventBus) {
        let prev_period = self.period();

        self.tick_accumulator += (dt.max(0.0) as f64) * TICKS_PER_SECOND;
        let whole_ticks = self.tick_accumulator.floor() as u64;

        if whole_ticks > 0 {
            self.tick_accumulator -= whole_ticks as f64;
            self.total_ticks = self.total_ticks.wrapping_add(whole_ticks);

            let new_period = self.period();
            if new_period != prev_period {
                events.emit(GameEvent::DayPeriodChanged {
                    previous: prev_period,
                    current: new_period,
                    day_count: self.day_count(),
                });

                match new_period {
                    DayPeriod::Day => events.emit(GameEvent::DayStarted {
                        day_count: self.day_count(),
                    }),
                    DayPeriod::Night => events.emit(GameEvent::NightStarted {
                        day_count: self.day_count(),
                    }),
                    _ => {}
                }
            }
        }
    }
}
