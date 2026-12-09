use glam::{EulerRot, Mat4, Quat, Vec3};
use glow::HasContext;

use crate::domain::inventory::ItemStack;
use crate::domain::player::Player;
use crate::domain::ports::WorldAccess;
use crate::domain::texture_atlas::compute_minecraft_box_uvs;
use crate::infrastructure::texture_loader::EntitySkinKey;

use super::dynamic_3d::{
    flush_dynamic_3d_batch, flush_dynamic_3d_batch_with_texture, push_box_uv_cube,
    push_tinted_block_cube, sample_normalized_sky_light,
};
use super::extruded_item::emit_extruded_instance;
use super::{AtmosphereParams, GlRenderer};

const FIRST_PERSON_ARM_SIZE: Vec3 = Vec3::new(0.18, 0.54, 0.18);

#[inline]
fn first_person_arm_base_rotation() -> Quat {
    // +Y da caixa do braço é o ombro (manga) e -Y é a mão/punho.
    // Inclina +110° em X para apontar o punho (-Y) para frente (-Z) e levemente para cima (+Y),
    // mantendo o ombro (+Y) atrás (+Z) no canto inferior direito, e gira em torno do eixo do braço.
    Quat::from_rotation_y(32.0_f32.to_radians())
        * Quat::from_rotation_x(110.0_f32.to_radians())
        * Quat::from_rotation_y(-35.0_f32.to_radians())
}

impl GlRenderer {
    /// Renderiza o item equipado na hotbar (bloco 3D ou item extrudado) ou o braço direito em 1ª pessoa.
    pub(super) unsafe fn render_first_person_hand(
        &mut self,
        gl: &glow::Context,
        viewport_size: (f32, f32),
        player: &Player,
        held_stack: Option<ItemStack>,
        world: &impl WorldAccess,
        atmosphere: AtmosphereParams,
    ) {
        let aspect = (viewport_size.0 / viewport_size.1.max(1.0)).max(0.1);
        // FOV dedicado de 70° para viewmodel estilo Minecraft (evita distorção de FOV alto)
        let vm_proj = Mat4::perspective_rh_gl(70.0_f32.to_radians(), aspect, 0.05, 10.0);

        let eye_pos = player.eye_position();
        let sky_light = sample_normalized_sky_light(world, eye_pos);

        // Balanço de caminhada baseado na velocidade horizontal do jogador
        let horiz_speed = Vec3::new(player.velocity.x, 0.0, player.velocity.z).length();
        let walk_bob = if player.on_ground && horiz_speed > 0.2 {
            let phase = player.walk_anim_phase;
            Vec3::new(phase.cos() * 0.014, (phase * 2.0).sin().abs() * 0.014, 0.0)
        } else {
            Vec3::ZERO
        };

        let swing_rot = if player.arm_swing_timer > 0.0 {
            let t = (player.arm_swing_timer / 0.24).clamp(0.0, 1.0);
            let s = (t * std::f32::consts::PI).sin();
            Quat::from_euler(EulerRot::YXZ, s * 0.45, -s * 0.65, 0.0)
        } else {
            Quat::IDENTITY
        };

        // Animação de mastigação / consumo
        let eat_offset = if player.is_eating {
            let p = player.eat_progress();
            let chew = (p * std::f32::consts::PI * 10.0).sin().abs();
            Vec3::new(-0.14, 0.06 + chew * 0.035, 0.12)
        } else {
            Vec3::ZERO
        };

        let mut scratch = std::mem::take(&mut self.dynamic_3d_scratch);
        scratch.clear();

        let mut use_player_skin = false;

        match held_stack {
            Some(stack) if stack.item.as_block().is_some() => {
                let block = stack.item.as_block().unwrap();
                let center = Vec3::new(0.42, -0.34, -0.68) + walk_bob + eat_offset;
                let rot = swing_rot
                    * Quat::from_euler(
                        EulerRot::YXZ,
                        -42.0_f32.to_radians(),
                        14.0_f32.to_radians(),
                        -6.0_f32.to_radians(),
                    );
                push_tinted_block_cube(
                    &mut scratch,
                    &self.atlas,
                    block,
                    center,
                    rot,
                    Vec3::splat(0.32),
                    0.0,
                    sky_light,
                );
            }
            Some(stack) if stack.item.as_food().is_some() => {
                let food = stack.item.as_food().unwrap();
                let template = self.food_extruded_mesh(food);
                let center = Vec3::new(0.40, -0.30, -0.64) + walk_bob + eat_offset;
                let rot = swing_rot
                    * Quat::from_euler(
                        EulerRot::YXZ,
                        -28.0_f32.to_radians(),
                        10.0_f32.to_radians(),
                        -18.0_f32.to_radians(),
                    );
                emit_extruded_instance(
                    &mut scratch,
                    &template,
                    center,
                    rot,
                    Vec3::splat(0.38),
                    sky_light,
                );
            }
            _ => {
                // Mão vazia (braço direito da skin do jogador em 1ª pessoa)
                let center = Vec3::new(0.48, -0.42, -0.58) + walk_bob;
                let rot = swing_rot * first_person_arm_base_rotation();
                let spec = self.entity_atlas.player_spec();
                let scale_x = (spec.width / 64).max(1);
                let scale_y = if spec.is_legacy_64x32 {
                    (spec.height / 32).max(1)
                } else {
                    (spec.height / 64).max(1)
                };
                let arm_uvs = compute_minecraft_box_uvs(
                    40 * scale_x,
                    16 * scale_y,
                    4 * scale_x,
                    12 * scale_y,
                    4 * scale_x,
                    spec.width.max(1),
                    spec.height.max(1),
                );
                push_box_uv_cube(
                    &mut scratch,
                    center,
                    rot,
                    FIRST_PERSON_ARM_SIZE,
                    arm_uvs,
                    0.0,
                    sky_light,
                );
                if spec.has_right_sleeve {
                    let sleeve_uvs = compute_minecraft_box_uvs(
                        40 * scale_x,
                        32 * scale_y,
                        4 * scale_x,
                        12 * scale_y,
                        4 * scale_x,
                        spec.width.max(1),
                        spec.height.max(1),
                    );
                    push_box_uv_cube(
                        &mut scratch,
                        center,
                        rot,
                        FIRST_PERSON_ARM_SIZE + Vec3::splat(0.022),
                        sleeve_uvs,
                        0.0,
                        sky_light,
                    );
                }
                use_player_skin = true;
            }
        }

        if !scratch.is_empty() {
            // Limpa apenas o depth buffer para que o viewmodel fique sempre à frente do terreno
            gl.clear(glow::DEPTH_BUFFER_BIT);
            if use_player_skin {
                if let Some(tex) = self.entity_atlas.texture(EntitySkinKey::Player) {
                    flush_dynamic_3d_batch_with_texture(gl, self, vm_proj, atmosphere, &scratch, tex);
                }
            } else {
                flush_dynamic_3d_batch(gl, self, vm_proj, atmosphere, &scratch);
            }
        }

        self.dynamic_3d_scratch = scratch;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn first_person_arm_points_hand_forward_and_shoulder_back() {
        let center = Vec3::new(0.48, -0.42, -0.58);
        let rot = first_person_arm_base_rotation();
        let half_h = FIRST_PERSON_ARM_SIZE.y * 0.5;

        let shoulder_pos = center + rot * Vec3::new(0.0, half_h, 0.0);
        let hand_pos = center + rot * Vec3::new(0.0, -half_h, 0.0);

        assert!(
            hand_pos.z < shoulder_pos.z,
            "Mão (-Y) deve apontar para frente (-Z) e ombro (+Y) para trás (+Z): hand={hand_pos:?}, shoulder={shoulder_pos:?}"
        );
        assert!(
            hand_pos.y > shoulder_pos.y,
            "Mão deve ficar acima do ombro no viewmodel: hand={hand_pos:?}, shoulder={shoulder_pos:?}"
        );
        assert!(
            hand_pos.x < shoulder_pos.x,
            "Mão deve apontar levemente para o centro da tela (-X) a partir do ombro (+X): hand={hand_pos:?}, shoulder={shoulder_pos:?}"
        );
    }
}
