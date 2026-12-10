use std::collections::HashMap;

use glam::{Mat4, Quat, Vec3};
use glow::HasContext;

use crate::application::mesher::Vertex;
use crate::domain::block::BlockId;
use crate::domain::inventory::FoodType;
use crate::domain::item_drop::DroppedItem;
use crate::domain::ports::WorldAccess;
use crate::domain::texture_atlas::{BlockFace, BoxUvRects, TextureUvProvider, UvRect};
use crate::infrastructure::texture_loader::TextureAtlas;

use super::extruded_item::emit_extruded_instance;
use super::{AtmosphereParams, GlRenderer};

use crate::components::{DropComponent, Transform};
use crate::ecs::World;

const DEFAULT_GRASS_TINT: [f32; 3] = [0.56, 0.84, 0.34];
const DEFAULT_FOLIAGE_TINT: [f32; 3] = [0.46, 0.74, 0.25];

/// Emite um bloco 3D com as UVs de suas 6 faces e aplica o tint de bioma (grama/folhas) quando necessário.
pub fn push_tinted_block_cube(
    verts: &mut Vec<Vertex>,
    atlas: &TextureAtlas,
    block: BlockId,
    center: Vec3,
    rot: Quat,
    size: Vec3,
    hurt_flash: f32,
    sky_light: f32,
) {
    let base_start = verts.len();
    let box_uvs = BoxUvRects {
        top: atlas.get_uv(block, BlockFace::Top),
        bottom: atlas.get_uv(block, BlockFace::Bottom),
        north: atlas.get_uv(block, BlockFace::South),
        south: atlas.get_uv(block, BlockFace::North),
        west: atlas.get_uv(block, BlockFace::West),
        east: atlas.get_uv(block, BlockFace::East),
    };
    push_box_uv_cube(verts, center, rot, size, box_uvs, hurt_flash, sky_light);

    match block {
        BlockId::Leaves => {
            for v in &mut verts[base_start..] {
                v.tint_color = DEFAULT_FOLIAGE_TINT;
            }
        }
        BlockId::Grass => {
            for v in verts[base_start..].iter_mut().take(6) {
                v.tint_color = DEFAULT_GRASS_TINT;
            }
            if let Some(ov) = atlas.get_face_overlay_uv(BlockId::Grass, BlockFace::South) {
                let ov_start = verts.len();
                push_box_uv_cube(
                    verts,
                    center,
                    rot,
                    size * 1.002,
                    BoxUvRects::uniform(ov),
                    hurt_flash,
                    sky_light,
                );
                for v in &mut verts[ov_start..] {
                    v.tint_color = DEFAULT_GRASS_TINT;
                }
            }
        }
        _ => {}
    }
}

/// Emite um cubo 3D rotacionado usando 3 UVs (Top/Bottom, Z-sides, X-sides) — usado em itens/blocos dropados.
pub fn push_textured_cube(
    verts: &mut Vec<Vertex>,
    center: Vec3,
    rot: Quat,
    size: Vec3,
    uvs: [UvRect; 3],
    hurt_flash: f32,
    sky_light: f32,
) {
    let box_uvs = BoxUvRects {
        top: uvs[0],
        bottom: uvs[0],
        north: uvs[1],
        south: uvs[1],
        west: uvs[2],
        east: uvs[2],
    };
    push_box_uv_cube(verts, center, rot, size, box_uvs, hurt_flash, sky_light);
}

/// Emite uma caixa 3D rotacionada com coordenadas UV independentes para as 6 faces (`BoxUvRects`).
/// Convenção local de mobs do RustyStones:
/// - Frente do mob = `+X` (mapeado para `box_uvs.north` — a face frontal na skin Minecraft)
/// - Costas do mob = `-X` (mapeado para `box_uvs.south`)
/// - Lado direito do mob = `+Z` (mapeado para `box_uvs.west`)
/// - Lado esquerdo do mob = `-Z` (mapeado para `box_uvs.east`)
pub fn push_box_uv_cube(
    verts: &mut Vec<Vertex>,
    center: Vec3,
    rot: Quat,
    size: Vec3,
    box_uvs: BoxUvRects,
    hurt_flash: f32,
    sky_light: f32,
) {
    let h = size * 0.5;
    let faces: [([Vec3; 4], f32, UvRect); 6] = [
        // Top (+Y)
        (
            [
                Vec3::new(-h.x, h.y, h.z),
                Vec3::new(h.x, h.y, h.z),
                Vec3::new(h.x, h.y, -h.z),
                Vec3::new(-h.x, h.y, -h.z),
            ],
            1.0,
            box_uvs.top,
        ),
        // Bottom (-Y)
        (
            [
                Vec3::new(-h.x, -h.y, -h.z),
                Vec3::new(h.x, -h.y, -h.z),
                Vec3::new(h.x, -h.y, h.z),
                Vec3::new(-h.x, -h.y, h.z),
            ],
            0.5,
            box_uvs.bottom,
        ),
        // Front (+X -> North na skin Minecraft)
        (
            [
                Vec3::new(h.x, -h.y, h.z),
                Vec3::new(h.x, -h.y, -h.z),
                Vec3::new(h.x, h.y, -h.z),
                Vec3::new(h.x, h.y, h.z),
            ],
            0.85,
            box_uvs.north,
        ),
        // Back (-X -> South na skin Minecraft)
        (
            [
                Vec3::new(-h.x, -h.y, -h.z),
                Vec3::new(-h.x, -h.y, h.z),
                Vec3::new(-h.x, h.y, h.z),
                Vec3::new(-h.x, h.y, -h.z),
            ],
            0.75,
            box_uvs.south,
        ),
        // Right (+Z -> West na skin Minecraft)
        (
            [
                Vec3::new(-h.x, -h.y, h.z),
                Vec3::new(h.x, -h.y, h.z),
                Vec3::new(h.x, h.y, h.z),
                Vec3::new(-h.x, h.y, h.z),
            ],
            0.72,
            box_uvs.west,
        ),
        // Left (-Z -> East na skin Minecraft)
        (
            [
                Vec3::new(h.x, -h.y, -h.z),
                Vec3::new(-h.x, -h.y, -h.z),
                Vec3::new(-h.x, h.y, -h.z),
                Vec3::new(h.x, h.y, -h.z),
            ],
            0.72,
            box_uvs.east,
        ),
    ];

    const QUAD_UV: [[f32; 2]; 4] = [[0.0, 1.0], [1.0, 1.0], [1.0, 0.0], [0.0, 0.0]];
    const TRI_ORDER: [usize; 6] = [0, 1, 2, 2, 3, 0];

    for (corners, shade, rect) in faces {
        for &idx in &TRI_ORDER {
            let p = center + (rot * corners[idx]);
            let corner_uv = QUAD_UV[idx];
            verts.push(Vertex {
                position: p.to_array(),
                shade,
                atlas_uv: [
                    if corner_uv[0] < 0.5 {
                        rect.u_min
                    } else {
                        rect.u_max
                    },
                    if corner_uv[1] < 0.5 {
                        rect.v_min
                    } else {
                        rect.v_max
                    },
                ],
                local_uv: [0.5, 0.5],
                hurt_flash,
                sky_light,
                tint_color: [1.0, 1.0, 1.0],
            });
        }
    }
}

/// Amostra a luz solar normalizada `(0.0..=1.0)` na posição 3D fornecida.
#[inline]
pub fn sample_normalized_sky_light(world: &impl WorldAccess, pos: Vec3) -> f32 {
    let wx = pos.x.floor() as i32;
    let wy = pos.y.floor() as i32;
    let wz = pos.z.floor() as i32;
    (world.get_sky_light(wx, wy, wz) as f32 / 15.0).clamp(0.0, 1.0)
}

pub fn build_drop_vertices(
    verts: &mut Vec<Vertex>,
    atlas: &TextureAtlas,
    food_meshes: &HashMap<FoodType, Vec<Vertex>>,
    ecs: &World,
    world: &impl WorldAccess,
) {
    let (Some(drops), Some(transforms)) =
        (ecs.storage::<DropComponent>(), ecs.storage::<Transform>())
    else {
        return;
    };

    for (idx, drop) in drops.iter() {
        let Some(transform) = transforms.get(idx) else {
            continue;
        };
        let bob = (drop.age * 3.0 + drop.spin_angle).sin() * 0.06;
        let rot = Quat::from_rotation_y(drop.spin_angle);
        let center = transform.position + Vec3::new(0.0, 0.18 + bob, 0.0);
        let sky_light = sample_normalized_sky_light(world, center);

        if let Some(block) = drop.item.as_block() {
            let uvs = [
                atlas.get_uv(block, BlockFace::Top),
                atlas.get_uv(block, BlockFace::South),
                atlas.get_uv(block, BlockFace::East),
            ];
            push_textured_cube(verts, center, rot, Vec3::splat(0.24), uvs, 0.0, sky_light);
        } else if let Some(food) = drop.item.as_food() {
            if let Some(template) = food_meshes.get(&food) {
                emit_extruded_instance(verts, template, center, rot, Vec3::splat(0.32), sky_light);
            }
        }
    }
}

pub(super) unsafe fn flush_dynamic_3d_batch(
    gl: &glow::Context,
    renderer: &GlRenderer,
    mvp: Mat4,
    atmosphere: AtmosphereParams,
    verts: &[Vertex],
) {
    flush_dynamic_3d_batch_with_texture(
        gl,
        renderer,
        mvp,
        atmosphere,
        verts,
        renderer.atlas.texture,
    );
}

pub(super) unsafe fn flush_dynamic_3d_batch_with_texture(
    gl: &glow::Context,
    renderer: &GlRenderer,
    mvp: Mat4,
    atmosphere: AtmosphereParams,
    verts: &[Vertex],
    texture: glow::Texture,
) {
    if verts.is_empty() {
        return;
    }
    gl.active_texture(glow::TEXTURE0);
    gl.bind_texture(glow::TEXTURE_2D, Some(texture));
    gl.use_program(Some(renderer.program));
    gl.uniform_1_i32(renderer.u_atlas_loc.as_ref(), 0);
    gl.uniform_matrix_4_f32_slice(renderer.u_mvp_loc.as_ref(), false, &mvp.to_cols_array());
    gl.uniform_1_f32(renderer.u_daylight_loc.as_ref(), atmosphere.daylight);
    gl.uniform_3_f32(
        renderer.u_sky_color_loc.as_ref(),
        atmosphere.sky_color.x,
        atmosphere.sky_color.y,
        atmosphere.sky_color.z,
    );
    gl.uniform_3_f32(
        renderer.u_fog_color_loc.as_ref(),
        atmosphere.fog_color.x,
        atmosphere.fog_color.y,
        atmosphere.fog_color.z,
    );

    gl.bind_vertex_array(Some(renderer.drop_vao));
    gl.bind_buffer(glow::ARRAY_BUFFER, Some(renderer.drop_vbo));
    let bytes = std::slice::from_raw_parts(
        verts.as_ptr() as *const u8,
        verts.len() * std::mem::size_of::<Vertex>(),
    );
    gl.buffer_data_u8_slice(glow::ARRAY_BUFFER, bytes, glow::DYNAMIC_DRAW);
    gl.draw_arrays(glow::TRIANGLES, 0, verts.len() as i32);
}

impl GlRenderer {
    pub(super) unsafe fn render_drops(
        &mut self,
        gl: &glow::Context,
        mvp: Mat4,
        ecs: &World,
        world: &impl WorldAccess,
        atmosphere: AtmosphereParams,
    ) {
        let Some(drops) = ecs.storage::<DropComponent>() else {
            return;
        };
        if drops.is_empty() {
            return;
        }
        for (_, drop) in drops.iter() {
            if let Some(food) = drop.item.as_food() {
                let _ = self.food_extruded_mesh(food);
            }
        }

        let mut scratch = std::mem::take(&mut self.dynamic_3d_scratch);
        scratch.clear();
        build_drop_vertices(&mut scratch, &self.atlas, &self.food_meshes, ecs, world);
        flush_dynamic_3d_batch(gl, self, mvp, atmosphere, &scratch);
        self.dynamic_3d_scratch = scratch;
    }
}
