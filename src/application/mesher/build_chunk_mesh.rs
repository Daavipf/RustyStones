use super::sample_corner_lighting::sample_corner_lighting;
use super::{ChunkMesh, Vertex, FACES};
use crate::domain::block::BlockId;
use crate::domain::chunk::{Chunk, CHUNK_DEPTH, CHUNK_HEIGHT, CHUNK_WIDTH};
use crate::domain::ports::WorldAccess;
use crate::domain::texture_atlas::{BlockFace, TextureUvProvider};

/// Retorna `true` se a face do bloco pode ser rotacionada aleatoriamente (padrão Minecraft).
#[inline]
fn supports_random_rotation(block: BlockId, face: BlockFace) -> bool {
    match block {
        BlockId::Stone | BlockId::Dirt | BlockId::Sand | BlockId::Leaves | BlockId::Bedrock => true,
        BlockId::Grass | BlockId::Wood | BlockId::Cactus => {
            matches!(face, BlockFace::Top | BlockFace::Bottom)
        }
        BlockId::Air => false,
    }
}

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

pub fn build_chunk_mesh(
    chunk: &Chunk,
    world: &impl WorldAccess,
    uv_provider: &impl TextureUvProvider,
) -> ChunkMesh {
    let mut vertices = Vec::with_capacity(2048);
    let mut indices = Vec::with_capacity(3072);

    let base_wx = chunk.coord.x * CHUNK_WIDTH as i32;
    let base_wz = chunk.coord.z * CHUNK_DEPTH as i32;

    const LOCAL_UVS: [[f32; 2]; 4] = [[0.0, 0.0], [1.0, 0.0], [1.0, 1.0], [0.0, 1.0]];

    for y in 0..CHUNK_HEIGHT {
        for z in 0..CHUNK_DEPTH {
            for x in 0..CHUNK_WIDTH {
                let block = chunk.get(x, y, z);
                if !block.is_solid() {
                    continue;
                }

                let wx = base_wx + x as i32;
                let wy = y as i32;
                let wz = base_wz + z as i32;
                let rot_steps = position_rotation_steps(wx, wy, wz);

                for face_def in &FACES {
                    let nx = wx + face_def.normal[0];
                    let ny = wy + face_def.normal[1];
                    let nz = wz + face_def.normal[2];

                    if !world.get_block(nx, ny, nz).is_solid() {
                        let start_idx = vertices.len() as u32;
                        let uv_rect = uv_provider.get_uv(block, face_def.face);

                        // Atenção: em OpenGL o topo da imagem .png (v_min) corresponde ao topo do bloco (Y=1.0)
                        let mut face_atlas_uvs = [
                            [uv_rect.u_min, uv_rect.v_max],
                            [uv_rect.u_max, uv_rect.v_max],
                            [uv_rect.u_max, uv_rect.v_min],
                            [uv_rect.u_min, uv_rect.v_min],
                        ];

                        if supports_random_rotation(block, face_def.face) {
                            face_atlas_uvs.rotate_left(rot_steps);
                        }

                        let mut corner_ao = [1.0_f32; 4];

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

                            vertices.push(Vertex {
                                position: [
                                    wx as f32 + face_def.corners[i][0],
                                    wy as f32 + face_def.corners[i][1],
                                    wz as f32 + face_def.corners[i][2],
                                ],
                                shade: face_def.shade * ao,
                                atlas_uv: face_atlas_uvs[i],
                                local_uv: LOCAL_UVS[i],
                                hurt_flash: 0.0,
                                sky_light,
                            });
                        }

                        // Inverte a diagonal do quad quando necessário para evitar artefatos de interpolação de AO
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
                }
            }
        }
    }

    ChunkMesh { vertices, indices }
}
