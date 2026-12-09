use super::sample_corner_lighting::sample_corner_lighting;
use super::{ChunkMesh, FaceDef, Vertex, FACES};
use crate::domain::block::{BlockDefinition, BlockId, BlockRenderLayer};
use crate::domain::chunk::{Chunk, CHUNK_DEPTH, CHUNK_HEIGHT, CHUNK_WIDTH};
use crate::domain::ports::WorldAccess;
use crate::domain::texture_atlas::{BlockFace, TextureUvProvider, UvRect};

const NEUTRAL_TINT: [f32; 3] = [1.0, 1.0, 1.0];
const LOCAL_UVS: [[f32; 2]; 4] = [[0.0, 0.0], [1.0, 0.0], [1.0, 1.0], [0.0, 1.0]];

/// Hash espacial determinístico (0..4) baseado nas coordenadas mundiais do bloco.
#[inline]
fn position_rotation_steps(wx: i32, wy: i32, wz: i32) -> usize {
    let mut h =
        (wx as u32).wrapping_mul(3129871) ^ (wz as u32).wrapping_mul(116129781) ^ (wy as u32);
    h = h
        .wrapping_mul(h)
        .wrapping_mul(42317861)
        .wrapping_add(h.wrapping_mul(11));
    ((h >> 16) & 3) as usize
}

#[inline]
fn should_render_face(neighbor: &BlockDefinition) -> bool {
    if !neighbor.solid {
        return true;
    }
    match neighbor.render_layer {
        BlockRenderLayer::Opaque => false,
        BlockRenderLayer::Cutout => true,
    }
}

/// Amostra média 3x3 dos biomas vizinhos (Biome Blend estilo Minecraft).
#[inline]
fn sample_blended_biome_tints(world: &impl WorldAccess, wx: i32, wz: i32) -> ([f32; 3], [f32; 3]) {
    let mut g_acc = [0.0_f32; 3];
    let mut f_acc = [0.0_f32; 3];
    for dz in -1..=1 {
        for dx in -1..=1 {
            let (g, f) = world.biome_tint_at(wx + dx, wz + dz);
            g_acc[0] += g[0];
            g_acc[1] += g[1];
            g_acc[2] += g[2];
            f_acc[0] += f[0];
            f_acc[1] += f[1];
            f_acc[2] += f[2];
        }
    }
    let inv = 1.0 / 9.0;
    (
        [g_acc[0] * inv, g_acc[1] * inv, g_acc[2] * inv],
        [f_acc[0] * inv, f_acc[1] * inv, f_acc[2] * inv],
    )
}

#[inline]
fn resolve_face_tint(
    block: BlockId,
    face: BlockFace,
    grass_tint: [f32; 3],
    foliage_tint: [f32; 3],
) -> [f32; 3] {
    match block {
        BlockId::Grass if face == BlockFace::Top => grass_tint,
        BlockId::Leaves => foliage_tint,
        _ => NEUTRAL_TINT,
    }
}

#[allow(clippy::too_many_arguments)]
fn emit_face_quad(
    vertices: &mut Vec<Vertex>,
    indices: &mut Vec<u32>,
    wx: i32,
    wy: i32,
    wz: i32,
    face_def: &FaceDef,
    uv_rect: UvRect,
    rotate_steps: Option<usize>,
    corner_ao: [f32; 4],
    corner_sky: [f32; 4],
    tint_color: [f32; 3],
) {
    let start_idx = vertices.len() as u32;
    let mut face_atlas_uvs = [
        [uv_rect.u_min, uv_rect.v_max],
        [uv_rect.u_max, uv_rect.v_max],
        [uv_rect.u_max, uv_rect.v_min],
        [uv_rect.u_min, uv_rect.v_min],
    ];

    if let Some(steps) = rotate_steps {
        face_atlas_uvs.rotate_left(steps);
    }

    for i in 0..4 {
        vertices.push(Vertex {
            position: [
                wx as f32 + face_def.corners[i][0],
                wy as f32 + face_def.corners[i][1],
                wz as f32 + face_def.corners[i][2],
            ],
            shade: face_def.shade * corner_ao[i],
            atlas_uv: face_atlas_uvs[i],
            local_uv: LOCAL_UVS[i],
            hurt_flash: 0.0,
            sky_light: corner_sky[i],
            tint_color,
        });
    }

    if corner_ao[0] + corner_ao[2] < corner_ao[1] + corner_ao[3] {
        indices.extend_from_slice(&[
            start_idx + 1,
            start_idx + 2,
            start_idx + 3,
            start_idx + 3,
            start_idx,
            start_idx + 1,
        ]);
    } else {
        indices.extend_from_slice(&[
            start_idx,
            start_idx + 1,
            start_idx + 2,
            start_idx + 2,
            start_idx + 3,
            start_idx,
        ]);
    }
}

pub fn build_chunk_mesh(
    chunk: &Chunk,
    world: &impl WorldAccess,
    uv_provider: &impl TextureUvProvider,
) -> ChunkMesh {
    let mut vertices = Vec::with_capacity(2048);
    let mut indices = Vec::with_capacity(3072);

    let base_wx = chunk.coord.x * CHUNK_WIDTH as i32;
    let base_wz = chunk.coord.z * CHUNK_DEPTH as i32;

    // Pré-calcula o Biome Blend 16x16 uma única vez por chunk
    let mut grass_tints = [[NEUTRAL_TINT; CHUNK_WIDTH]; CHUNK_DEPTH];
    let mut foliage_tints = [[NEUTRAL_TINT; CHUNK_WIDTH]; CHUNK_DEPTH];
    for lz in 0..CHUNK_DEPTH {
        for lx in 0..CHUNK_WIDTH {
            let (g, f) =
                sample_blended_biome_tints(world, base_wx + lx as i32, base_wz + lz as i32);
            grass_tints[lz][lx] = g;
            foliage_tints[lz][lx] = f;
        }
    }

    for y in 0..CHUNK_HEIGHT {
        for z in 0..CHUNK_DEPTH {
            for x in 0..CHUNK_WIDTH {
                let block = chunk.get(x, y, z);
                let block_def = block.def();
                if !block_def.solid {
                    continue;
                }

                let wx = base_wx + x as i32;
                let wy = y as i32;
                let wz = base_wz + z as i32;
                let rot_steps = position_rotation_steps(wx, wy, wz);
                let grass_tint = grass_tints[z][x];
                let foliage_tint = foliage_tints[z][x];

                for face_def in &FACES {
                    let nx = wx + face_def.normal[0];
                    let ny = wy + face_def.normal[1];
                    let nz = wz + face_def.normal[2];
                    let neighbor_def = world.get_block(nx, ny, nz).def();

                    if should_render_face(neighbor_def) {
                        let mut corner_ao = [1.0_f32; 4];
                        let mut corner_sky = [1.0_f32; 4];

                        for i in 0..4 {
                            let (ao, sky_light) = sample_corner_lighting(
                                world,
                                nx,
                                ny,
                                nz,
                                face_def.normal,
                                face_def.corners[i],
                            );
                            corner_ao[i] = ao;
                            corner_sky[i] = sky_light;
                        }

                        let rotate = if block_def.rotation_policy.supports_face(face_def.face) {
                            Some(rot_steps)
                        } else {
                            None
                        };

                        let base_uv = uv_provider.get_uv(block, face_def.face);
                        let base_tint =
                            resolve_face_tint(block, face_def.face, grass_tint, foliage_tint);

                        emit_face_quad(
                            &mut vertices,
                            &mut indices,
                            wx,
                            wy,
                            wz,
                            face_def,
                            base_uv,
                            rotate,
                            corner_ao,
                            corner_sky,
                            base_tint,
                        );

                        // Camada coplanar de overlay colorido por bioma (ex.: borda da grama nas laterais)
                        if let Some(overlay_uv) =
                            uv_provider.get_face_overlay_uv(block, face_def.face)
                        {
                            emit_face_quad(
                                &mut vertices,
                                &mut indices,
                                wx,
                                wy,
                                wz,
                                face_def,
                                overlay_uv,
                                rotate,
                                corner_ao,
                                corner_sky,
                                grass_tint,
                            );
                        }
                    }
                }
            }
        }
    }

    ChunkMesh { vertices, indices }
}
