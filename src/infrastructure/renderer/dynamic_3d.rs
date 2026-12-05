use glam::{Mat4, Quat, Vec3};
use glow::HasContext;

use crate::application::mesher::Vertex;
use crate::domain::block::BlockId;
use crate::domain::item_drop::DroppedItem;
use crate::domain::ports::WorldAccess;
use crate::domain::texture_atlas::{BlockFace, TextureUvProvider, UvRect};
use crate::infrastructure::texture_loader::TextureAtlas;

use super::GlRenderer;

/// Cubo unitário canônico (`[-0.5, 0.5]^3`) compartilhado por drops e modelos de mobs.
/// `face_kind`: `0 = Top`, `1 = Bottom`, `2 = Side`.
#[rustfmt::skip]
pub const UNIT_CUBE: [([f32; 3], f32, [f32; 2], usize); 36] = [
    // Top (+Y)
    ([-0.5, 0.5, 0.5], 1.0, [0.0, 1.0], 0), ([0.5, 0.5, 0.5], 1.0, [1.0, 1.0], 0), ([0.5, 0.5, -0.5], 1.0, [1.0, 0.0], 0),
    ([0.5, 0.5, -0.5], 1.0, [1.0, 0.0], 0), ([-0.5, 0.5, -0.5], 1.0, [0.0, 0.0], 0), ([-0.5, 0.5, 0.5], 1.0, [0.0, 1.0], 0),
    // Bottom (-Y)
    ([-0.5, -0.5, -0.5], 0.5, [0.0, 1.0], 1), ([0.5, -0.5, -0.5], 0.5, [1.0, 1.0], 1), ([0.5, -0.5, 0.5], 0.5, [1.0, 0.0], 1),
    ([0.5, -0.5, 0.5], 0.5, [1.0, 0.0], 1), ([-0.5, -0.5, 0.5], 0.5, [0.0, 0.0], 1), ([-0.5, -0.5, -0.5], 0.5, [0.0, 1.0], 1),
    // North (-Z)
    ([0.5, -0.5, -0.5], 0.8, [0.0, 1.0], 2), ([-0.5, -0.5, -0.5], 0.8, [1.0, 1.0], 2), ([-0.5, 0.5, -0.5], 0.8, [1.0, 0.0], 2),
    ([-0.5, 0.5, -0.5], 0.8, [1.0, 0.0], 2), ([0.5, 0.5, -0.5], 0.8, [0.0, 0.0], 2), ([0.5, -0.5, -0.5], 0.8, [0.0, 1.0], 2),
    // South (+Z)
    ([-0.5, -0.5, 0.5], 0.8, [0.0, 1.0], 2), ([0.5, -0.5, 0.5], 0.8, [1.0, 1.0], 2), ([0.5, 0.5, 0.5], 0.8, [1.0, 0.0], 2),
    ([0.5, 0.5, 0.5], 0.8, [1.0, 0.0], 2), ([-0.5, 0.5, 0.5], 0.8, [0.0, 0.0], 2), ([-0.5, -0.5, 0.5], 0.8, [0.0, 1.0], 2),
    // West (-X)
    ([-0.5, -0.5, -0.5], 0.65, [0.0, 1.0], 2), ([-0.5, -0.5, 0.5], 0.65, [1.0, 1.0], 2), ([-0.5, 0.5, 0.5], 0.65, [1.0, 0.0], 2),
    ([-0.5, 0.5, 0.5], 0.65, [1.0, 0.0], 2), ([-0.5, 0.5, -0.5], 0.65, [0.0, 0.0], 2), ([-0.5, -0.5, -0.5], 0.65, [0.0, 1.0], 2),
    // East (+X)
    ([0.5, -0.5, 0.5], 0.65, [0.0, 1.0], 2), ([0.5, -0.5, -0.5], 0.65, [1.0, 1.0], 2), ([0.5, 0.5, -0.5], 0.65, [1.0, 0.0], 2),
    ([0.5, 0.5, -0.5], 0.65, [1.0, 0.0], 2), ([0.5, 0.5, 0.5], 0.65, [0.0, 0.0], 2), ([0.5, -0.5, 0.5], 0.65, [0.0, 1.0], 2),
];

/// Emite um cubo texturizado orientado e escalado para `verts`.
/// `face_uvs` = `[top, bottom, side]`.
pub fn push_textured_cube(
    verts: &mut Vec<Vertex>,
    center: Vec3,
    rotation: Quat,
    scale: Vec3,
    face_uvs: [UvRect; 3],
    hurt_flash: f32,
    sky_light: f32,
) {
    for &(corner, shade, corner_uv, face_kind) in &UNIT_CUBE {
        let rect = face_uvs[face_kind];
        let p = center + (rotation * (Vec3::from(corner) * scale));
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
        });
    }
}

pub(super) unsafe fn flush_dynamic_3d_batch(
    gl: &glow::Context,
    program: glow::Program,
    vao: glow::VertexArray,
    vbo: glow::Buffer,
    u_mvp_loc: Option<&glow::UniformLocation>,
    mvp: Mat4,
    verts: &[Vertex],
) {
    if verts.is_empty() {
        return;
    }
    gl.use_program(Some(program));
    gl.bind_vertex_array(Some(vao));
    gl.bind_buffer(glow::ARRAY_BUFFER, Some(vbo));
    let bytes = std::slice::from_raw_parts(
        verts.as_ptr() as *const u8,
        verts.len() * std::mem::size_of::<Vertex>(),
    );
    gl.buffer_data_u8_slice(glow::ARRAY_BUFFER, bytes, glow::DYNAMIC_DRAW);
    gl.uniform_matrix_4_f32_slice(u_mvp_loc, false, &mvp.to_cols_array());
    gl.draw_arrays(glow::TRIANGLES, 0, verts.len() as i32);
}

#[inline]
pub fn sample_normalized_sky_light(world: &impl WorldAccess, pos: Vec3) -> f32 {
    let raw = world.get_sky_light(
        pos.x.floor() as i32,
        pos.y.floor() as i32,
        pos.z.floor() as i32,
    );
    (raw as f32 / 15.0).clamp(0.0, 1.0)
}

pub fn build_drop_vertices(
    verts: &mut Vec<Vertex>,
    atlas: &TextureAtlas,
    drops: &[DroppedItem],
    world: &impl WorldAccess,
) {
    for drop in drops {
        let block = drop.item.as_block().unwrap_or(BlockId::Stone);
        let face_uvs = [
            atlas.get_uv(block, BlockFace::Top),
            atlas.get_uv(block, BlockFace::Bottom),
            atlas.get_uv(block, BlockFace::South),
        ];
        let bob = (drop.age * 3.5).sin() * 0.06 + 0.06;
        let rot = Quat::from_rotation_y(drop.spin_angle);
        let center = drop.position + Vec3::new(0.0, bob, 0.0);
        let sky_light = sample_normalized_sky_light(world, center);
        push_textured_cube(
            verts,
            center,
            rot,
            Vec3::splat(0.28),
            face_uvs,
            0.0,
            sky_light,
        );
    }
}

impl GlRenderer {
    pub(super) unsafe fn render_drops(
        &mut self,
        gl: &glow::Context,
        mvp: Mat4,
        drops: &[DroppedItem],
        world: &impl WorldAccess,
    ) {
        if drops.is_empty() {
            return;
        }
        self.dynamic_3d_scratch.clear();
        build_drop_vertices(&mut self.dynamic_3d_scratch, &self.atlas, drops, world);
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
