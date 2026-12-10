use glam::{Mat4, Quat, Vec3};

use crate::application::mesher::Vertex;
use crate::domain::entity::{Entity, MobKind};
use crate::domain::ports::WorldAccess;
use crate::domain::texture_atlas::{compute_minecraft_box_uvs, EntityTextureProvider};
use crate::infrastructure::texture_loader::{EntitySkinKey, EntityTextureAtlas};

use super::dynamic_3d::{
    flush_dynamic_3d_batch_with_texture, push_box_uv_cube, sample_normalized_sky_light,
};
use super::{AtmosphereParams, GlRenderer};

use crate::components::{Health, MobBrain, Transform, WalkAnimation};
use crate::ecs::World;

/// Definição declarativa de uma parte articulada de mob com Box-UV no padrão Minecraft.
/// - `uv_origin`: coordenada `(tex_x, tex_y)` em pixels na textura base (`64x32` ou `64x64`).
/// - `uv_dims`: dimensões `[w, h, d]` em texels no layout UV unwrap do Minecraft.
/// - `swing_sign`: `0.0` = rígida, `1.0` = `+swing`, `-1.0` = `-swing`.
struct MobPartDef {
    offset: [f32; 3],
    size: [f32; 3],
    uv_origin: [u32; 2],
    uv_dims: [u32; 3],
    swing_sign: f32,
}

const PIG_PARTS: &[MobPartDef] = &[
    // Corpo (tex_x=28, tex_y=8, w=10, h=16, d=8)
    MobPartDef {
        offset: [0.00, 0.52, 0.00],
        size: [0.95, 0.48, 0.52],
        uv_origin: [28, 8],
        uv_dims: [10, 16, 8],
        swing_sign: 0.0,
    },
    // Cabeça (tex_x=0, tex_y=0, w=8, h=8, d=8)
    MobPartDef {
        offset: [0.55, 0.62, 0.00],
        size: [0.42, 0.42, 0.42],
        uv_origin: [0, 0],
        uv_dims: [8, 8, 8],
        swing_sign: 0.0,
    },
    // Focinho 3D saliente (tex_x=16, tex_y=16, w=4, h=3, d=1)
    MobPartDef {
        offset: [0.785, 0.56, 0.00],
        size: [0.06, 0.16, 0.22],
        uv_origin: [16, 16],
        uv_dims: [4, 3, 1],
        swing_sign: 0.0,
    },
    // Perna Dianteira Direita (tex_x=0, tex_y=16, w=4, h=6, d=4)
    MobPartDef {
        offset: [0.30, 0.16, 0.16],
        size: [0.18, 0.32, 0.18],
        uv_origin: [0, 16],
        uv_dims: [4, 6, 4],
        swing_sign: 1.0,
    },
    // Perna Dianteira Esquerda
    MobPartDef {
        offset: [0.30, 0.16, -0.16],
        size: [0.18, 0.32, 0.18],
        uv_origin: [0, 16],
        uv_dims: [4, 6, 4],
        swing_sign: -1.0,
    },
    // Perna Traseira Direita
    MobPartDef {
        offset: [-0.30, 0.16, 0.16],
        size: [0.18, 0.32, 0.18],
        uv_origin: [0, 16],
        uv_dims: [4, 6, 4],
        swing_sign: -1.0,
    },
    // Perna Traseira Esquerda
    MobPartDef {
        offset: [-0.30, 0.16, -0.16],
        size: [0.18, 0.32, 0.18],
        uv_origin: [0, 16],
        uv_dims: [4, 6, 4],
        swing_sign: 1.0,
    },
];

const SHEEP_BASE_PARTS: &[MobPartDef] = &[
    // Corpo tosado (tex_x=28, tex_y=8, w=8, h=16, d=6)
    MobPartDef {
        offset: [0.00, 0.72, 0.00],
        size: [0.98, 0.54, 0.54],
        uv_origin: [28, 8],
        uv_dims: [8, 16, 6],
        swing_sign: 0.0,
    },
    // Cabeça (tex_x=0, tex_y=0, w=6, h=6, d=8)
    MobPartDef {
        offset: [0.60, 0.88, 0.00],
        size: [0.38, 0.36, 0.36],
        uv_origin: [0, 0],
        uv_dims: [6, 6, 8],
        swing_sign: 0.0,
    },
    // Perna Dianteira Direita (tex_x=0, tex_y=16, w=4, h=12, d=4)
    MobPartDef {
        offset: [0.32, 0.24, 0.18],
        size: [0.18, 0.48, 0.18],
        uv_origin: [0, 16],
        uv_dims: [4, 12, 4],
        swing_sign: 1.0,
    },
    // Perna Dianteira Esquerda
    MobPartDef {
        offset: [0.32, 0.24, -0.18],
        size: [0.18, 0.48, 0.18],
        uv_origin: [0, 16],
        uv_dims: [4, 12, 4],
        swing_sign: -1.0,
    },
    // Perna Traseira Direita
    MobPartDef {
        offset: [-0.32, 0.24, 0.18],
        size: [0.18, 0.48, 0.18],
        uv_origin: [0, 16],
        uv_dims: [4, 12, 4],
        swing_sign: -1.0,
    },
    // Perna Traseira Esquerda
    MobPartDef {
        offset: [-0.32, 0.24, -0.18],
        size: [0.18, 0.48, 0.18],
        uv_origin: [0, 16],
        uv_dims: [4, 12, 4],
        swing_sign: 1.0,
    },
];

/// Camada externa de lã (`sheep_fur.png`) inflada ao redor do corpo, cabeça e topo das pernas.
const SHEEP_FUR_PARTS: &[MobPartDef] = &[
    // Casaco de lã do tronco (tex_x=28, tex_y=8, w=8, h=16, d=6)
    MobPartDef {
        offset: [0.00, 0.72, 0.00],
        size: [1.08, 0.65, 0.65],
        uv_origin: [28, 8],
        uv_dims: [8, 16, 6],
        swing_sign: 0.0,
    },
    // Touca de lã da cabeça (tex_x=0, tex_y=0, w=6, h=6, d=6)
    MobPartDef {
        offset: [0.55, 0.90, 0.00],
        size: [0.34, 0.42, 0.42],
        uv_origin: [0, 0],
        uv_dims: [6, 6, 6],
        swing_sign: 0.0,
    },
    // Lã superior das 4 pernas (tex_x=0, tex_y=16, w=4, h=6, d=4)
    MobPartDef {
        offset: [0.32, 0.36, 0.18],
        size: [0.23, 0.28, 0.23],
        uv_origin: [0, 16],
        uv_dims: [4, 6, 4],
        swing_sign: 1.0,
    },
    MobPartDef {
        offset: [0.32, 0.36, -0.18],
        size: [0.23, 0.28, 0.23],
        uv_origin: [0, 16],
        uv_dims: [4, 6, 4],
        swing_sign: -1.0,
    },
    MobPartDef {
        offset: [-0.32, 0.36, 0.18],
        size: [0.23, 0.28, 0.23],
        uv_origin: [0, 16],
        uv_dims: [4, 6, 4],
        swing_sign: -1.0,
    },
    MobPartDef {
        offset: [-0.32, 0.36, -0.18],
        size: [0.23, 0.28, 0.23],
        uv_origin: [0, 16],
        uv_dims: [4, 6, 4],
        swing_sign: 1.0,
    },
];

const ZOMBIE_PARTS: &[MobPartDef] = &[
    // Cabeça (tex_x=0, tex_y=0, w=8, h=8, d=8)
    MobPartDef {
        offset: [0.00, 1.56, 0.00],
        size: [0.46, 0.46, 0.46],
        uv_origin: [0, 0],
        uv_dims: [8, 8, 8],
        swing_sign: 0.0,
    },
    // Tronco (tex_x=16, tex_y=16, w=8, h=12, d=4)
    MobPartDef {
        offset: [0.00, 1.02, 0.00],
        size: [0.26, 0.64, 0.48],
        uv_origin: [16, 16],
        uv_dims: [8, 12, 4],
        swing_sign: 0.0,
    },
    // Braço Direito estendido (tex_x=40, tex_y=16, w=4, h=12, d=4)
    MobPartDef {
        offset: [0.32, 1.22, 0.34],
        size: [0.64, 0.20, 0.20],
        uv_origin: [40, 16],
        uv_dims: [4, 12, 4],
        swing_sign: 0.0,
    },
    // Braço Esquerdo estendido (tex_x=32, tex_y=48, w=4, h=12, d=4)
    MobPartDef {
        offset: [0.32, 1.22, -0.34],
        size: [0.64, 0.20, 0.20],
        uv_origin: [32, 48],
        uv_dims: [4, 12, 4],
        swing_sign: 0.0,
    },
    // Perna Direita (tex_x=0, tex_y=16, w=4, h=12, d=4)
    MobPartDef {
        offset: [0.00, 0.36, 0.13],
        size: [0.22, 0.72, 0.22],
        uv_origin: [0, 16],
        uv_dims: [4, 12, 4],
        swing_sign: 1.0,
    },
    // Perna Esquerda (tex_x=16, tex_y=48, w=4, h=12, d=4)
    MobPartDef {
        offset: [0.00, 0.36, -0.13],
        size: [0.22, 0.72, 0.22],
        uv_origin: [16, 48],
        uv_dims: [4, 12, 4],
        swing_sign: -1.0,
    },
];

fn base_parts_for_mob(kind: MobKind) -> &'static [MobPartDef] {
    match kind {
        MobKind::Pig => PIG_PARTS,
        MobKind::Sheep => SHEEP_BASE_PARTS,
        MobKind::Zombie => ZOMBIE_PARTS,
    }
}

#[allow(clippy::too_many_arguments)]
fn emit_mob_parts(
    verts: &mut Vec<Vertex>,
    kind: MobKind,
    position: Vec3,
    yaw: f32,
    invuln_timer: f32,
    walk_anim_phase: f32,
    parts: &[MobPartDef],
    tex_w: u32,
    tex_h: u32,
    world: &impl WorldAccess,
) {
    let rot_y = Quat::from_rotation_y(-yaw);
    let hurt_flash = if invuln_timer > 0.0 {
        0.45 + 0.25 * (invuln_timer * 24.0).sin().abs()
    } else {
        0.0
    };
    let swing = walk_anim_phase.sin() * 0.45;
    let (_, height) = kind.dimensions();
    let sample_pos = position + Vec3::new(0.0, height * 0.5, 0.0);
    let sky_light = sample_normalized_sky_light(world, sample_pos);

    for part in parts {
        let box_uvs = compute_minecraft_box_uvs(
            part.uv_origin[0],
            part.uv_origin[1],
            part.uv_dims[0],
            part.uv_dims[1],
            part.uv_dims[2],
            tex_w,
            tex_h,
        );
        let part_rot = if part.swing_sign != 0.0 {
            Quat::from_rotation_z(swing * part.swing_sign)
        } else {
            Quat::IDENTITY
        };
        let world_offset = position + (rot_y * Vec3::from(part.offset));
        push_box_uv_cube(
            verts,
            world_offset,
            rot_y * part_rot,
            Vec3::from(part.size),
            box_uvs,
            hurt_flash,
            sky_light,
        );
    }
}

pub fn build_entity_vertices_for_skin(
    verts: &mut Vec<Vertex>,
    entity_atlas: &EntityTextureAtlas,
    ecs: &World,
    skin_key: EntitySkinKey,
    world: &impl WorldAccess,
) {
    let (Some(mobs), Some(transforms)) = (ecs.storage::<MobBrain>(), ecs.storage::<Transform>())
    else {
        return;
    };
    let healths = ecs.storage::<Health>();
    let anims = ecs.storage::<WalkAnimation>();

    for (idx, brain) in mobs.iter() {
        let Some(transform) = transforms.get(idx) else {
            continue;
        };
        let invuln = healths
            .and_then(|s| s.get(idx))
            .map(|h| h.invuln_timer)
            .unwrap_or(0.0);
        let phase = anims
            .and_then(|s| s.get(idx))
            .map(|a| a.phase)
            .unwrap_or(0.0);

        match skin_key {
            EntitySkinKey::Pig if brain.kind == MobKind::Pig => {
                let (tw, th) = entity_atlas.skin_dimensions(MobKind::Pig);
                emit_mob_parts(
                    verts,
                    MobKind::Pig,
                    transform.position,
                    transform.yaw,
                    invuln,
                    phase,
                    base_parts_for_mob(MobKind::Pig),
                    tw,
                    th,
                    world,
                );
            }
            EntitySkinKey::Sheep if brain.kind == MobKind::Sheep => {
                let (tw, th) = entity_atlas.skin_dimensions(MobKind::Sheep);
                emit_mob_parts(
                    verts,
                    MobKind::Sheep,
                    transform.position,
                    transform.yaw,
                    invuln,
                    phase,
                    base_parts_for_mob(MobKind::Sheep),
                    tw,
                    th,
                    world,
                );
            }
            EntitySkinKey::SheepFur if brain.kind == MobKind::Sheep => {
                let (tw, th) = entity_atlas
                    .fur_dimensions(MobKind::Sheep)
                    .unwrap_or((64, 32));
                emit_mob_parts(
                    verts,
                    MobKind::Sheep,
                    transform.position,
                    transform.yaw,
                    invuln,
                    phase,
                    SHEEP_FUR_PARTS,
                    tw,
                    th,
                    world,
                );
            }
            EntitySkinKey::Zombie if brain.kind == MobKind::Zombie => {
                let (tw, th) = entity_atlas.skin_dimensions(MobKind::Zombie);
                emit_mob_parts(
                    verts,
                    MobKind::Zombie,
                    transform.position,
                    transform.yaw,
                    invuln,
                    phase,
                    base_parts_for_mob(MobKind::Zombie),
                    tw,
                    th,
                    world,
                );
            }
            _ => {}
        }
    }
}

impl GlRenderer {
    pub(super) unsafe fn render_entities(
        &mut self,
        gl: &glow::Context,
        mvp: Mat4,
        ecs: &World,
        world: &impl WorldAccess,
        atmosphere: AtmosphereParams,
    ) {
        let Some(mobs) = ecs.storage::<MobBrain>() else {
            return;
        };
        if mobs.is_empty() {
            return;
        }
        let mut scratch = std::mem::take(&mut self.dynamic_3d_scratch);

        for skin_key in EntitySkinKey::MOB_KEYS {
            let Some(texture) = self.entity_atlas.texture(skin_key) else {
                continue;
            };
            scratch.clear();
            build_entity_vertices_for_skin(&mut scratch, &self.entity_atlas, ecs, skin_key, world);
            flush_dynamic_3d_batch_with_texture(gl, self, mvp, atmosphere, &scratch, texture);
        }

        self.dynamic_3d_scratch = scratch;
    }
}
