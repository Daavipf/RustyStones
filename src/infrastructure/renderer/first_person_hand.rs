use glam::{EulerRot, Mat4, Quat, Vec3};
use glow::HasContext;

use crate::domain::block::BlockId;
use crate::domain::inventory::ItemStack;
use crate::domain::player::Player;
use crate::domain::ports::WorldAccess;
use crate::domain::texture_atlas::{BlockFace, BoxUvRects, TextureUvProvider};

use super::dynamic_3d::{
    flush_dynamic_3d_batch, push_box_uv_cube, push_textured_cube, sample_normalized_sky_light,
};
use super::extruded_item::emit_extruded_instance;
use super::{AtmosphereParams, GlRenderer};

const DEFAULT_GRASS_TINT: [f32; 3] = [0.56, 0.84, 0.34];
const DEFAULT_FOLIAGE_TINT: [f32; 3] = [0.46, 0.74, 0.25];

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
            let phase = player.position.x * 2.2 + player.position.z * 2.2;
            Vec3::new(phase.cos() * 0.014, (phase * 2.0).sin().abs() * 0.014, 0.0)
        } else {
            Vec3::ZERO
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

        match held_stack {
            Some(stack) if stack.item.as_block().is_some() => {
                let block = stack.item.as_block().unwrap();
                let center = Vec3::new(0.42, -0.34, -0.68) + walk_bob + eat_offset;
                let rot = Quat::from_euler(
                    EulerRot::YXZ,
                    -42.0_f32.to_radians(),
                    14.0_f32.to_radians(),
                    -6.0_f32.to_radians(),
                );
                let size = Vec3::splat(0.32);

                let box_uvs = BoxUvRects {
                    top: self.atlas.get_uv(block, BlockFace::Top),
                    bottom: self.atlas.get_uv(block, BlockFace::Bottom),
                    north: self.atlas.get_uv(block, BlockFace::South),
                    south: self.atlas.get_uv(block, BlockFace::North),
                    west: self.atlas.get_uv(block, BlockFace::West),
                    east: self.atlas.get_uv(block, BlockFace::East),
                };
                push_box_uv_cube(&mut scratch, center, rot, size, box_uvs, 0.0, sky_light);

                // Aplica tint de bioma na folha ou overlay lateral na grama na mão
                match block {
                    BlockId::Leaves => {
                        for v in &mut scratch {
                            v.tint_color = DEFAULT_FOLIAGE_TINT;
                        }
                    }
                    BlockId::Grass => {
                        // Aplica tint verde no topo (primeiros 6 vértices)
                        for v in scratch.iter_mut().take(6) {
                            v.tint_color = DEFAULT_GRASS_TINT;
                        }
                        if let Some(ov) = self
                            .atlas
                            .get_face_overlay_uv(BlockId::Grass, BlockFace::South)
                        {
                            let ov_start = scratch.len();
                            let ov_box = BoxUvRects::uniform(ov);
                            push_box_uv_cube(
                                &mut scratch,
                                center,
                                rot,
                                size * 1.002,
                                ov_box,
                                0.0,
                                sky_light,
                            );
                            for v in &mut scratch[ov_start..] {
                                v.tint_color = DEFAULT_GRASS_TINT;
                            }
                        }
                    }
                    _ => {}
                }
            }
            Some(stack) if stack.item.as_food().is_some() => {
                let food = stack.item.as_food().unwrap();
                let template = self.food_extruded_mesh(food);
                let center = Vec3::new(0.40, -0.30, -0.64) + walk_bob + eat_offset;
                let rot = Quat::from_euler(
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
                // Mão vazia (braço direito em 1ª pessoa)
                let center = Vec3::new(0.46, -0.44, -0.64) + walk_bob;
                let rot = Quat::from_euler(
                    EulerRot::YXZ,
                    -36.0_f32.to_radians(),
                    -28.0_f32.to_radians(),
                    16.0_f32.to_radians(),
                );
                let arm_uv = self.atlas.get_uv(BlockId::Sand, BlockFace::South);
                push_textured_cube(
                    &mut scratch,
                    center,
                    rot,
                    Vec3::new(0.18, 0.52, 0.18),
                    [arm_uv; 3],
                    0.0,
                    sky_light,
                );
                // Tom de pele cálido sobre o braço
                for v in &mut scratch {
                    v.tint_color = [0.88, 0.68, 0.54];
                }
            }
        }

        if !scratch.is_empty() {
            // Limpa apenas o depth buffer para que o viewmodel fique sempre à frente do terreno
            gl.clear(glow::DEPTH_BUFFER_BIT);
            flush_dynamic_3d_batch(gl, self, vm_proj, atmosphere, &scratch);
        }

        self.dynamic_3d_scratch = scratch;
    }
}
