use super::WorldTime;
use glam::Vec3;

impl WorldTime {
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
}
