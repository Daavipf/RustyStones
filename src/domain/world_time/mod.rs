mod day_count;
mod day_period;
mod day_progress;
mod day_ticks;
mod fog_color;
mod formatted_clock;
mod new;
mod period;
mod sky_color;
mod sky_light_level;
mod sun_angle;
mod sun_direction;
mod sun_intensity;
mod total_ticks;
mod update;

/// Quantidade de ticks em um dia completo (20 minutos reais a 20 ticks/s).
pub const TICKS_PER_DAY: u64 = 24_000;
/// Taxa fixa de conversão de segundos reais para ticks do mundo.
pub const TICKS_PER_SECOND: f64 = 20.0;

/// Períodos distintos do ciclo diário.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DayPeriod {
    /// Amanhecer (ticks 23_000..24_000 e 0..1_000)
    Sunrise,
    /// Dia pleno (ticks 1_000..12_000)
    Day,
    /// Entardecer (ticks 12_000..13_500)
    Sunset,
    /// Noite (ticks 13_500..23_000)
    Night,
}

/// Representação temporal e atmosférica do mundo.
#[derive(Debug, Clone)]
pub struct WorldTime {
    /// Total de ticks acumulados desde a criação do mundo.
    pub(super) total_ticks: u64,
    /// Acumulador fracionário para manter determinismo independente do framerate.
    pub(super) tick_accumulator: f64,
}

impl Default for WorldTime {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::events::{EventBus, GameEvent};

    #[test]
    fn deterministic_tick_progression() {
        let mut time = WorldTime::new();
        let mut bus = EventBus::new();

        // 10 segundos a 20 ticks/s = 200 ticks
        time.update(10.0, &mut bus);
        assert_eq!(time.total_ticks(), 1_200);
        assert_eq!(time.period(), DayPeriod::Day);
        assert_eq!(time.sky_light_level(), 15);
    }

    #[test]
    fn day_to_night_transition_emits_events() {
        let mut time = WorldTime::new();
        let mut bus = EventBus::new();

        // Avança 625 segundos (12.500 ticks) -> tick 13.500 (início da noite)
        time.update(625.0, &mut bus);
        assert_eq!(time.period(), DayPeriod::Night);
        assert!(time.sky_light_level() <= 6);

        let events: Vec<_> = bus.drain().collect();
        assert!(events
            .iter()
            .any(|e| matches!(e, GameEvent::NightStarted { day_count: 1 })));
    }
}
