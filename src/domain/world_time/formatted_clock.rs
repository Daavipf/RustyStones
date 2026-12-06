use super::{WorldTime, TICKS_PER_DAY};

impl WorldTime {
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
