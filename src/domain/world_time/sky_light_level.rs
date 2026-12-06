use super::WorldTime;

impl WorldTime {
    /// Nível discreto de luz do céu no padrão voxel (`0..=15`).
    /// Noite profunda mantém nível mínimo `4` (luar) e dia pleno atinge `15`.
    pub fn sky_light_level(&self) -> u8 {
        let intensity = self.sun_intensity();
        (4.0 + intensity * 11.0).round().clamp(0.0, 15.0) as u8
    }
}
