use super::WorldTime;

impl WorldTime {
    /// Fator contínuo de intensidade da luz solar (`0.0` noite profunda a `1.0` meio-dia).
    pub fn sun_intensity(&self) -> f32 {
        let height = self.sun_angle().sin();
        // Transição suave no crepúsculo (-0.25 a +0.35 de altura solar)
        let raw = ((height + 0.25) / 0.60).clamp(0.0, 1.0);
        // Curva smoothstep para evitar cortes bruscos na iluminação
        raw * raw * (3.0 - 2.0 * raw)
    }
}
