use glam::Mat4;

use super::AppRuntime;
use crate::application::game_state::GameState;
use crate::infrastructure::renderer::GlRenderer;

impl AppRuntime {
    pub(super) fn compute_mvp(&self) -> Mat4 {
        let aspect_ratio = self.viewport_size.0 / self.viewport_size.1.max(1.0);
        if self.game_state.is_panoramic_camera() {
            GlRenderer::panoramic_mvp(
                self.session.spawn_pos,
                self.panoramic_time,
                aspect_ratio,
                70.0_f32.to_radians(),
            )
        } else {
            let target_fov =
                if self.session.player.is_sprinting && self.game_state == GameState::Playing {
                    78.0_f32
                } else {
                    70.0_f32
                };
            let proj = Mat4::perspective_rh_gl(target_fov.to_radians(), aspect_ratio, 0.1, 250.0);
            proj * self.session.player.view_matrix()
        }
    }
}
