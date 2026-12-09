use glam::{Mat3, Mat4};

use super::AppRuntime;
use crate::application::game_state::GameState;
use crate::domain::player::CameraMode;
use crate::infrastructure::renderer::{CameraMatrices, GlRenderer};

impl AppRuntime {
    pub(super) fn compute_camera(&self) -> CameraMatrices {
        let aspect_ratio = self.viewport_size.0 / self.viewport_size.1.max(1.0);
        if self.game_state.is_panoramic_camera() {
            GlRenderer::panoramic_camera(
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
            let view = self.session.player.view_matrix();
            let camera_pos = match self.session.player.camera_mode {
                CameraMode::FirstPerson => self.session.player.eye_position(),
                CameraMode::ThirdPerson => self.session.player.third_person_camera_pos(),
            };
            CameraMatrices {
                mvp: proj * view,
                sky_vp: proj * Mat4::from_mat3(Mat3::from_mat4(view)),
                camera_pos,
            }
        }
    }
}
