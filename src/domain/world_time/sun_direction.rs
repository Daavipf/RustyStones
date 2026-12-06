use super::WorldTime;
use glam::Vec3;

impl WorldTime {
    /// Vetor normalizado apontando na direção do sol (plano XY).
    #[inline]
    pub fn sun_direction(&self) -> Vec3 {
        let angle = self.sun_angle();
        Vec3::new(angle.cos(), angle.sin(), 0.0).normalize()
    }
}
