use super::WorldTime;
use glam::Vec3;

impl WorldTime {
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
}
