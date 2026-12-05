use glam::Vec3;
use std::f32::consts::TAU;

use super::events::{EventBus, GameEvent};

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

impl DayPeriod {
    pub fn from_day_ticks(day_ticks: u64) -> Self {
        match day_ticks {
            0..=999 | 23_000..=23_999 => Self::Sunrise,
            1_000..=11_999 => Self::Day,
            12_000..=13_499 => Self::Sunset,
            _ => Self::Night,
        }
    }

    pub fn as_str(self) -> &'static str {
        match self {
            Self::Sunrise => "Nascer do Sol",
            Self::Day => "Dia",
            Self::Sunset => "Por do Sol",
            Self::Night => "Noite",
        }
    }
}

/// Representação temporal e atmosférica do mundo.
#[derive(Debug, Clone)]
pub struct WorldTime {
    /// Total de ticks acumulados desde a criação do mundo.
    total_ticks: u64,
    /// Acumulador fracionário para manter determinismo independente do framerate.
    tick_accumulator: f64,
}

impl Default for WorldTime {
    fn default() -> Self {
        Self::new()
    }
}

impl WorldTime {
    /// Inicia o mundo no começo da manhã (tick 1000, equivalente a 07:00).
    pub fn new() -> Self {
        Self {
            total_ticks: 1_000,
            tick_accumulator: 0.0,
        }
    }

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

    /// Ticks totais desde o início do mundo.
    #[inline]
    pub fn total_ticks(&self) -> u64 {
        self.total_ticks
    }

    /// Ticks dentro do dia atual (`0..24_000`).
    #[inline]
    pub fn day_ticks(&self) -> u64 {
        self.total_ticks % TICKS_PER_DAY
    }

    /// Número do dia atual (iniciando em 1).
    #[inline]
    pub fn day_count(&self) -> u64 {
        (self.total_ticks / TICKS_PER_DAY) + 1
    }

    /// Progresso normalizado do dia (`0.0..1.0`), incluindo fração de tick para suavidade visual.
    #[inline]
    pub fn day_progress(&self) -> f32 {
        let exact_ticks = (self.day_ticks() as f64) + self.tick_accumulator;
        (exact_ticks / (TICKS_PER_DAY as f64)) as f32
    }

    /// Período atual do dia.
    #[inline]
    pub fn period(&self) -> DayPeriod {
        DayPeriod::from_day_ticks(self.day_ticks())
    }

    /// Ângulo solar em radianos:
    /// - `0.0`: Nascer do sol (horizonte leste)
    /// - `PI / 2`: Meio-dia (zênite, tick 6000)
    /// - `PI`: Pôr do sol (horizonte oeste, tick 12000)
    /// - `3 * PI / 2`: Meia-noite (nadir, tick 18000)
    #[inline]
    pub fn sun_angle(&self) -> f32 {
        self.day_progress() * TAU
    }

    /// Vetor normalizado apontando na direção do sol (plano XY).
    #[inline]
    pub fn sun_direction(&self) -> Vec3 {
        let angle = self.sun_angle();
        Vec3::new(angle.cos(), angle.sin(), 0.0).normalize()
    }

    /// Fator contínuo de intensidade da luz solar (`0.0` noite profunda a `1.0` meio-dia).
    pub fn sun_intensity(&self) -> f32 {
        let height = self.sun_angle().sin();
        // Transição suave no crepúsculo (-0.25 a +0.35 de altura solar)
        let raw = ((height + 0.25) / 0.60).clamp(0.0, 1.0);
        // Curva smoothstep para evitar cortes bruscos na iluminação
        raw * raw * (3.0 - 2.0 * raw)
    }

    /// Nível discreto de luz do céu no padrão voxel (`0..=15`).
    /// Noite profunda mantém nível mínimo `4` (luar) e dia pleno atinge `15`.
    pub fn sky_light_level(&self) -> u8 {
        let intensity = self.sun_intensity();
        (4.0 + intensity * 11.0).round().clamp(0.0, 15.0) as u8
    }

    /// Cor RGB normalizada (`0.0..=1.0`) da abóbada celeste para o instante atual.
    pub fn sky_color(&self) -> Vec3 {
        let day_sky = Vec3::new(0.47, 0.66, 1.00);
        let night_sky = Vec3::new(0.02, 0.03, 0.08);
        let twilight_sky = Vec3::new(0.88, 0.42, 0.22);

        let height = self.sun_angle().sin();
        // Fator de crepúsculo: pico quando o sol cruza o horizonte (height ~= 0)
        let twilight_weight = (1.0 - (height.abs() / 0.30).min(1.0)).powi(2);

        let base_sky = night_sky.lerp(day_sky, self.sun_intensity());
        base_sky.lerp(twilight_sky, twilight_weight * 0.65)
    }

    /// Cor RGB da névoa/horizonte, ligeiramente mais clara e quente que o zênite.
    pub fn fog_color(&self) -> Vec3 {
        let day_fog = Vec3::new(0.70, 0.82, 0.98);
        let night_fog = Vec3::new(0.04, 0.05, 0.11);
        let twilight_fog = Vec3::new(0.95, 0.52, 0.28);

        let height = self.sun_angle().sin();
        let twilight_weight = (1.0 - (height.abs() / 0.32).min(1.0)).powi(2);

        let base_fog = night_fog.lerp(day_fog, self.sun_intensity());
        base_fog.lerp(twilight_fog, twilight_weight * 0.75)
    }

    /// Formata o horário do mundo no padrão relógio 24h (`HH:MM`).
    pub fn formatted_clock(&self) -> String {
        // Tick 0 = 06:00 no padrão Minecraft
        let shifted_ticks = (self.day_ticks() + 6_000) % TICKS_PER_DAY;
        let total_minutes = (shifted_ticks * 1_440) / TICKS_PER_DAY;
        let hours = total_minutes / 60;
        let minutes = total_minutes % 60;
        format!("{:02}:{:02}", hours, minutes)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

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
