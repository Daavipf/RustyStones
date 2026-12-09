use glam::{EulerRot, Mat4, Quat, Vec3};

use crate::application::mesher::Vertex;
use crate::domain::inventory::ItemStack;
use crate::domain::player::{CameraMode, Player};
use crate::domain::ports::WorldAccess;
use crate::domain::texture_atlas::compute_minecraft_box_uvs;
use crate::infrastructure::texture_loader::{EntitySkinKey, PlayerSkinSpec};

use super::dynamic_3d::{
    flush_dynamic_3d_batch, flush_dynamic_3d_batch_with_texture, push_box_uv_cube,
    push_tinted_block_cube, sample_normalized_sky_light,
};
use super::extruded_item::emit_extruded_instance;
use super::{AtmosphereParams, GlRenderer};

/// Escala padrão do modelo do jogador (32 pixels de altura = 1.80 blocos).
const PX: f32 = 1.8 / 32.0;

struct PlayerPose {
    body_rot: Quat,
    hip_pivot: Vec3,
    torso_rot: Quat,
    neck_pivot: Vec3,
    head_rot: Quat,
    r_shoulder_pivot: Vec3,
    l_shoulder_pivot: Vec3,
    r_arm_rot: Quat,
    l_arm_rot: Quat,
    r_leg_rot: Quat,
    l_leg_rot: Quat,
    sky_light: f32,
    hurt_flash: f32,
}

fn compute_player_pose(player: &Player, world: &impl WorldAccess) -> PlayerPose {
    let body_rot = Quat::from_rotation_y(-player.body_yaw);
    let hurt_flash = if player.health.is_invulnerable() {
        0.45 + 0.25 * (player.health.invulnerability_timer * 24.0).sin().abs()
    } else {
        0.0
    };
    let sample_pos = player.position + Vec3::new(0.0, 0.9, 0.0);
    let sky_light = sample_normalized_sky_light(world, sample_pos);

    let (hip_pivot, torso_rot, leg_base_tilt) = if player.is_sneaking {
        (
            Vec3::new(-0.07, 0.64, 0.0),
            Quat::from_rotation_z(-0.42),
            0.30_f32,
        )
    } else {
        (
            Vec3::new(0.0, 12.0 * PX, 0.0),
            Quat::IDENTITY,
            0.0_f32,
        )
    };

    let neck_pivot = hip_pivot + torso_rot * Vec3::new(0.0, 12.0 * PX, 0.0);
    let r_shoulder_pivot = hip_pivot + torso_rot * Vec3::new(0.0, 10.0 * PX, 6.0 * PX);
    let l_shoulder_pivot = hip_pivot + torso_rot * Vec3::new(0.0, 10.0 * PX, -6.0 * PX);

    let walk_swing = player.walk_anim_phase.sin() * 0.65 * player.walk_anim_amount;
    let idle_phase = player.anim_time * 2.2;
    let idle_flare = 0.04 + idle_phase.cos().abs() * 0.025;
    let idle_sway_z = idle_phase.sin() * 0.03;

    let punch_swing = if player.arm_swing_timer > 0.0 {
        let t = (player.arm_swing_timer / 0.24).clamp(0.0, 1.0);
        (t * std::f32::consts::PI).sin() * 1.35
    } else {
        0.0
    };

    let eat_raise = if player.is_eating {
        1.15 + (player.eat_progress() * std::f32::consts::PI * 8.0).sin() * 0.14
    } else {
        0.0
    };

    // Em 3ª pessoa, a cabeça segue o corpo (alinhada naturalmente ao caminhar e ao orbitar em 360°),
    // enquanto em 1ª pessoa acompanharia o pitch da câmera.
    let head_rot = match player.camera_mode {
        CameraMode::FirstPerson => Quat::from_rotation_z(player.pitch),
        CameraMode::ThirdPerson => {
            let subtle_tilt = if player.is_eating { -0.15 } else { 0.0 };
            Quat::from_rotation_z(subtle_tilt)
        }
    };

    let r_arm_z = -walk_swing + idle_sway_z + punch_swing + eat_raise;
    let l_arm_z = walk_swing - idle_sway_z;
    let r_arm_rot = torso_rot * Quat::from_rotation_z(r_arm_z) * Quat::from_rotation_x(-idle_flare);
    let l_arm_rot = torso_rot * Quat::from_rotation_z(l_arm_z) * Quat::from_rotation_x(idle_flare);

    let r_leg_rot = Quat::from_rotation_z(leg_base_tilt + walk_swing);
    let l_leg_rot = Quat::from_rotation_z(leg_base_tilt - walk_swing);

    PlayerPose {
        body_rot,
        hip_pivot,
        torso_rot,
        neck_pivot,
        head_rot,
        r_shoulder_pivot,
        l_shoulder_pivot,
        r_arm_rot,
        l_arm_rot,
        r_leg_rot,
        l_leg_rot,
        sky_light,
        hurt_flash,
    }
}

#[allow(clippy::too_many_arguments)]
fn emit_skin_box(
    verts: &mut Vec<Vertex>,
    base_pos: Vec3,
    body_rot: Quat,
    pivot_local: Vec3,
    part_rot: Quat,
    center_from_pivot: Vec3,
    size: Vec3,
    uv_origin: [u32; 2],
    uv_dims: [u32; 3],
    spec: PlayerSkinSpec,
    hurt_flash: f32,
    sky_light: f32,
) {
    let scale_x = (spec.width / 64).max(1);
    let scale_y = if spec.is_legacy_64x32 {
        (spec.height / 32).max(1)
    } else {
        (spec.height / 64).max(1)
    };

    let box_uvs = compute_minecraft_box_uvs(
        uv_origin[0] * scale_x,
        uv_origin[1] * scale_y,
        uv_dims[0] * scale_x,
        uv_dims[1] * scale_y,
        uv_dims[2] * scale_x,
        spec.width.max(1),
        spec.height.max(1),
    );

    let world_center = base_pos + (body_rot * (pivot_local + (part_rot * center_from_pivot)));
    push_box_uv_cube(
        verts,
        world_center,
        body_rot * part_rot,
        size,
        box_uvs,
        hurt_flash,
        sky_light,
    );
}

/// Constrói todos os vértices do modelo 3D do jogador seguindo o padrão de skin 64x64 (e legado 64x32).
pub fn build_player_vertices(
    verts: &mut Vec<Vertex>,
    player: &Player,
    spec: PlayerSkinSpec,
    world: &impl WorldAccess,
) {
    let pose = compute_player_pose(player, world);
    let base = player.position;

    // 1. Cabeça (8x8x8) e Chapéu / Overlay (Hat)
    let head_size = Vec3::splat(8.0 * PX);
    let head_center = Vec3::new(0.0, 4.0 * PX, 0.0);
    emit_skin_box(
        verts,
        base,
        pose.body_rot,
        pose.neck_pivot,
        pose.head_rot,
        head_center,
        head_size,
        [0, 0],
        [8, 8, 8],
        spec,
        pose.hurt_flash,
        pose.sky_light,
    );
    if spec.has_hat {
        emit_skin_box(
            verts,
            base,
            pose.body_rot,
            pose.neck_pivot,
            pose.head_rot,
            head_center,
            head_size + Vec3::splat(1.0 * PX),
            [32, 0],
            [8, 8, 8],
            spec,
            pose.hurt_flash,
            pose.sky_light,
        );
    }

    // 2. Tronco (4x12x8) e Jaqueta / Overlay (Jacket)
    let torso_size = Vec3::new(4.0 * PX, 12.0 * PX, 8.0 * PX);
    let torso_center = Vec3::new(0.0, 6.0 * PX, 0.0);
    emit_skin_box(
        verts,
        base,
        pose.body_rot,
        pose.hip_pivot,
        pose.torso_rot,
        torso_center,
        torso_size,
        [16, 16],
        [8, 12, 4],
        spec,
        pose.hurt_flash,
        pose.sky_light,
    );
    if spec.has_jacket {
        emit_skin_box(
            verts,
            base,
            pose.body_rot,
            pose.hip_pivot,
            pose.torso_rot,
            torso_center,
            torso_size + Vec3::splat(0.5 * PX),
            [16, 32],
            [8, 12, 4],
            spec,
            pose.hurt_flash,
            pose.sky_light,
        );
    }

    // 3. Braço Direito e Manga Direita
    let limb_size = Vec3::new(4.0 * PX, 12.0 * PX, 4.0 * PX);
    let arm_center = Vec3::new(0.0, -4.0 * PX, 0.0);
    emit_skin_box(
        verts,
        base,
        pose.body_rot,
        pose.r_shoulder_pivot,
        pose.r_arm_rot,
        arm_center,
        limb_size,
        [40, 16],
        [4, 12, 4],
        spec,
        pose.hurt_flash,
        pose.sky_light,
    );
    if spec.has_right_sleeve {
        emit_skin_box(
            verts,
            base,
            pose.body_rot,
            pose.r_shoulder_pivot,
            pose.r_arm_rot,
            arm_center,
            limb_size + Vec3::splat(0.5 * PX),
            [40, 32],
            [4, 12, 4],
            spec,
            pose.hurt_flash,
            pose.sky_light,
        );
    }

    // 4. Braço Esquerdo e Manga Esquerda
    let l_arm_uv = if spec.is_legacy_64x32 {
        [40, 16]
    } else {
        [32, 48]
    };
    emit_skin_box(
        verts,
        base,
        pose.body_rot,
        pose.l_shoulder_pivot,
        pose.l_arm_rot,
        arm_center,
        limb_size,
        l_arm_uv,
        [4, 12, 4],
        spec,
        pose.hurt_flash,
        pose.sky_light,
    );
    if spec.has_left_sleeve {
        emit_skin_box(
            verts,
            base,
            pose.body_rot,
            pose.l_shoulder_pivot,
            pose.l_arm_rot,
            arm_center,
            limb_size + Vec3::splat(0.5 * PX),
            [48, 48],
            [4, 12, 4],
            spec,
            pose.hurt_flash,
            pose.sky_light,
        );
    }

    // 5. Perna Direita e Calça Direita
    let r_hip_pivot = Vec3::new(pose.hip_pivot.x, pose.hip_pivot.y, 2.0 * PX);
    let leg_center = Vec3::new(0.0, -6.0 * PX, 0.0);
    emit_skin_box(
        verts,
        base,
        pose.body_rot,
        r_hip_pivot,
        pose.r_leg_rot,
        leg_center,
        limb_size,
        [0, 16],
        [4, 12, 4],
        spec,
        pose.hurt_flash,
        pose.sky_light,
    );
    if spec.has_right_pant {
        emit_skin_box(
            verts,
            base,
            pose.body_rot,
            r_hip_pivot,
            pose.r_leg_rot,
            leg_center,
            limb_size + Vec3::splat(0.5 * PX),
            [0, 32],
            [4, 12, 4],
            spec,
            pose.hurt_flash,
            pose.sky_light,
        );
    }

    // 6. Perna Esquerda e Calça Esquerda
    let l_hip_pivot = Vec3::new(pose.hip_pivot.x, pose.hip_pivot.y, -2.0 * PX);
    let l_leg_uv = if spec.is_legacy_64x32 {
        [0, 16]
    } else {
        [16, 48]
    };
    emit_skin_box(
        verts,
        base,
        pose.body_rot,
        l_hip_pivot,
        pose.l_leg_rot,
        leg_center,
        limb_size,
        l_leg_uv,
        [4, 12, 4],
        spec,
        pose.hurt_flash,
        pose.sky_light,
    );
    if spec.has_left_pant {
        emit_skin_box(
            verts,
            base,
            pose.body_rot,
            l_hip_pivot,
            pose.l_leg_rot,
            leg_center,
            limb_size + Vec3::splat(0.5 * PX),
            [0, 48],
            [4, 12, 4],
            spec,
            pose.hurt_flash,
            pose.sky_light,
        );
    }
}

impl GlRenderer {
    pub(super) unsafe fn render_player_third_person(
        &mut self,
        gl: &glow::Context,
        mvp: Mat4,
        player: &Player,
        held_stack: Option<ItemStack>,
        world: &impl WorldAccess,
        atmosphere: AtmosphereParams,
    ) {
        let Some(player_tex) = self.entity_atlas.texture(EntitySkinKey::Player) else {
            return;
        };
        let spec = self.entity_atlas.player_spec();

        let mut scratch = std::mem::take(&mut self.dynamic_3d_scratch);
        scratch.clear();
        build_player_vertices(&mut scratch, player, spec, world);
        flush_dynamic_3d_batch_with_texture(gl, self, mvp, atmosphere, &scratch, player_tex);

        // Renderiza o item equipado na mão direita do jogador em 3ª pessoa
        if let Some(stack) = held_stack {
            if let Some(food) = stack.item.as_food() {
                let _ = self.food_extruded_mesh(food);
            }
            scratch.clear();
            let pose = compute_player_pose(player, world);
            let hand_local = pose.r_shoulder_pivot
                + pose.r_arm_rot * Vec3::new(2.2 * PX, -9.8 * PX, 0.0);
            let hand_world = player.position + (pose.body_rot * hand_local);

            if let Some(block) = stack.item.as_block() {
                let item_rot = pose.body_rot
                    * pose.r_arm_rot
                    * Quat::from_euler(
                        EulerRot::YXZ,
                        25.0_f32.to_radians(),
                        -18.0_f32.to_radians(),
                        12.0_f32.to_radians(),
                    );
                push_tinted_block_cube(
                    &mut scratch,
                    &self.atlas,
                    block,
                    hand_world,
                    item_rot,
                    Vec3::splat(0.24),
                    pose.hurt_flash,
                    pose.sky_light,
                );
            } else if let Some(food) = stack.item.as_food() {
                if let Some(template) = self.food_meshes.get(&food) {
                    let item_rot = pose.body_rot
                        * pose.r_arm_rot
                        * Quat::from_euler(
                            EulerRot::YXZ,
                            90.0_f32.to_radians(),
                            -20.0_f32.to_radians(),
                            0.0,
                        );
                    emit_extruded_instance(
                        &mut scratch,
                        template,
                        hand_world,
                        item_rot,
                        Vec3::splat(0.32),
                        pose.sky_light,
                    );
                }
            }

            if !scratch.is_empty() {
                flush_dynamic_3d_batch(gl, self, mvp, atmosphere, &scratch);
            }
        }

        self.dynamic_3d_scratch = scratch;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::block::BlockId;

    struct ClearSkyWorld;

    impl WorldAccess for ClearSkyWorld {
        fn get_block(&self, _wx: i32, _wy: i32, _wz: i32) -> BlockId {
            BlockId::Air
        }
        fn set_block(&mut self, _wx: i32, _wy: i32, _wz: i32, _block: BlockId) -> bool {
            false
        }
        fn get_sky_light(&self, _wx: i32, _wy: i32, _wz: i32) -> u8 {
            15
        }
    }

    #[test]
    fn player_model_builds_expected_vertices_and_bounds() {
        let player = Player::new(Vec3::ZERO);
        let spec = PlayerSkinSpec {
            width: 64,
            height: 64,
            is_legacy_64x32: false,
            has_hat: true,
            has_jacket: true,
            has_right_sleeve: true,
            has_left_sleeve: true,
            has_right_pant: true,
            has_left_pant: true,
        };
        let mut verts = Vec::new();
        build_player_vertices(&mut verts, &player, spec, &ClearSkyWorld);

        // 6 partes base + 6 overlays = 12 caixas * 36 vértices = 432 vértices
        assert_eq!(verts.len(), 432);

        let mut min_y = f32::MAX;
        let mut max_y = f32::MIN;
        for v in &verts {
            min_y = min_y.min(v.position[1]);
            max_y = max_y.max(v.position[1]);
            assert!(v.atlas_uv[0] >= 0.0 && v.atlas_uv[0] <= 1.0);
            assert!(v.atlas_uv[1] >= 0.0 && v.atlas_uv[1] <= 1.0);
        }
        // Pés em ~0.0 (com leve folga do overlay de 0.25px) e topo do chapéu em ~1.8 + 0.5px
        assert!(min_y > -0.05 && min_y < 0.02, "min_y inesperado: {min_y}");
        assert!(max_y > 1.79 && max_y < 1.88, "max_y inesperado: {max_y}");
    }
}
