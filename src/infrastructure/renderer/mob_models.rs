use glam::{Mat4, Quat, Vec3};

use crate::application::mesher::Vertex;
use crate::domain::block::BlockId;
use crate::domain::entity::{Entity, MobKind};
use crate::domain::ports::WorldAccess;
use crate::domain::texture_atlas::{BlockFace, TextureUvProvider};
use crate::infrastructure::texture_loader::TextureAtlas;

use super::dynamic_3d::{flush_dynamic_3d_batch, push_textured_cube, sample_normalized_sky_light};
use super::GlRenderer;

/// Definição declarativa de uma parte articulada de mob.
/// `swing_sign`: `0.0` = rígida, `1.0` = `+swing`, `-1.0` = `-swing`.
struct MobPartDef {
    offset: [f32; 3],
    size: [f32; 3],
    texture: BlockId,
    swing_sign: f32,
}

const PIG_PARTS: &[MobPartDef] = &[
    MobPartDef {
        offset: [0.00, 0.52, 0.00],
        size: [0.95, 0.48, 0.52],
        texture: BlockId::Dirt,
        swing_sign: 0.0,
    },
    MobPartDef {
        offset: [0.55, 0.62, 0.00],
        size: [0.42, 0.42, 0.42],
        texture: BlockId::Dirt,
        swing_sign: 0.0,
    },
    MobPartDef {
        offset: [0.30, 0.16, 0.16],
        size: [0.18, 0.32, 0.18],
        texture: BlockId::Dirt,
        swing_sign: 1.0,
    },
    MobPartDef {
        offset: [0.30, 0.16, -0.16],
        size: [0.18, 0.32, 0.18],
        texture: BlockId::Dirt,
        swing_sign: -1.0,
    },
    MobPartDef {
        offset: [-0.30, 0.16, 0.16],
        size: [0.18, 0.32, 0.18],
        texture: BlockId::Dirt,
        swing_sign: -1.0,
    },
    MobPartDef {
        offset: [-0.30, 0.16, -0.16],
        size: [0.18, 0.32, 0.18],
        texture: BlockId::Dirt,
        swing_sign: 1.0,
    },
];

const SHEEP_PARTS: &[MobPartDef] = &[
    MobPartDef {
        offset: [0.00, 0.72, 0.00],
        size: [1.05, 0.62, 0.62],
        texture: BlockId::Sand,
        swing_sign: 0.0,
    },
    MobPartDef {
        offset: [0.60, 0.88, 0.00],
        size: [0.38, 0.38, 0.38],
        texture: BlockId::Wood,
        swing_sign: 0.0,
    },
    MobPartDef {
        offset: [0.32, 0.24, 0.18],
        size: [0.18, 0.48, 0.18],
        texture: BlockId::Wood,
        swing_sign: 1.0,
    },
    MobPartDef {
        offset: [0.32, 0.24, -0.18],
        size: [0.18, 0.48, 0.18],
        texture: BlockId::Wood,
        swing_sign: -1.0,
    },
    MobPartDef {
        offset: [-0.32, 0.24, 0.18],
        size: [0.18, 0.48, 0.18],
        texture: BlockId::Wood,
        swing_sign: -1.0,
    },
    MobPartDef {
        offset: [-0.32, 0.24, -0.18],
        size: [0.18, 0.48, 0.18],
        texture: BlockId::Wood,
        swing_sign: 1.0,
    },
];

const ZOMBIE_PARTS: &[MobPartDef] = &[
    MobPartDef {
        offset: [0.00, 1.56, 0.00],
        size: [0.46, 0.46, 0.46],
        texture: BlockId::Leaves,
        swing_sign: 0.0,
    },
    MobPartDef {
        offset: [0.00, 1.02, 0.00],
        size: [0.28, 0.62, 0.50],
        texture: BlockId::Grass,
        swing_sign: 0.0,
    },
    MobPartDef {
        offset: [0.32, 1.20, 0.34],
        size: [0.62, 0.20, 0.20],
        texture: BlockId::Leaves,
        swing_sign: 0.0,
    },
    MobPartDef {
        offset: [0.32, 1.20, -0.34],
        size: [0.62, 0.20, 0.20],
        texture: BlockId::Leaves,
        swing_sign: 0.0,
    },
    MobPartDef {
        offset: [0.00, 0.36, 0.13],
        size: [0.22, 0.72, 0.22],
        texture: BlockId::Stone,
        swing_sign: 1.0,
    },
    MobPartDef {
        offset: [0.00, 0.36, -0.13],
        size: [0.22, 0.72, 0.22],
        texture: BlockId::Stone,
        swing_sign: -1.0,
    },
];

fn parts_for_mob(kind: MobKind) -> &'static [MobPartDef] {
    match kind {
        MobKind::Pig => PIG_PARTS,
        MobKind::Sheep => SHEEP_PARTS,
        MobKind::Zombie => ZOMBIE_PARTS,
    }
}

pub fn build_entity_vertices(
    verts: &mut Vec<Vertex>,
    atlas: &TextureAtlas,
    entities: &[Entity],
    world: &impl WorldAccess,
) {
    for ent in entities {
        let rot_y = Quat::from_rotation_y(-ent.yaw);
        let hurt_flash = if ent.health.is_invulnerable() {
            0.45 + 0.25 * (ent.health.invulnerability_timer * 24.0).sin().abs()
        } else {
            0.0
        };
        let swing = ent.walk_anim_phase.sin() * 0.45;
        let (_, height) = ent.kind.dimensions();
        let sample_pos = ent.position + Vec3::new(0.0, height * 0.5, 0.0);
        let sky_light = sample_normalized_sky_light(world, sample_pos);

        for part in parts_for_mob(ent.kind) {
            let rect = atlas.get_uv(part.texture, BlockFace::South);
            let part_rot = if part.swing_sign != 0.0 {
                Quat::from_rotation_z(swing * part.swing_sign)
            } else {
                Quat::IDENTITY
            };
            let world_offset = ent.position + (rot_y * Vec3::from(part.offset));
            push_textured_cube(
                verts,
                world_offset,
                rot_y * part_rot,
                Vec3::from(part.size),
                [rect; 3],
                hurt_flash,
                sky_light,
            );
        }
    }
}

impl GlRenderer {
    pub(super) unsafe fn render_entities(
        &mut self,
        gl: &glow::Context,
        mvp: Mat4,
        entities: &[Entity],
        world: &impl WorldAccess,
    ) {
        if entities.is_empty() {
            return;
        }
        self.dynamic_3d_scratch.clear();
        build_entity_vertices(&mut self.dynamic_3d_scratch, &self.atlas, entities, world);
        flush_dynamic_3d_batch(
            gl,
            self.program,
            self.drop_vao,
            self.drop_vbo,
            self.u_mvp_loc.as_ref(),
            mvp,
            &self.dynamic_3d_scratch,
        );
    }
}
