use super::WorldTime;
use std::f32::consts::TAU;

impl WorldTime {
    /// Ângulo solar em radianos:
    /// - `0.0`: Nascer do sol (horizonte leste)
    /// - `PI / 2`: Meio-dia (zênite, tick 6000)
    /// - `PI`: Pôr do sol (horizonte oeste, tick 12000)
    /// - `3 * PI / 2`: Meia-noite (nadir, tick 18000)
    #[inline]
    pub fn sun_angle(&self) -> f32 {
        self.day_progress() * TAU
    }
}
