use crate::domain::chunk::{Chunk, CHUNK_DEPTH, CHUNK_HEIGHT, CHUNK_WIDTH};
use crate::domain::ports::WorldAccess;
use crate::domain::texture_atlas::{BlockFace, TextureUvProvider};

#[repr(C)]
#[derive(Debug, Clone, Copy)]
pub struct Vertex {
    pub position: [f32; 3],
    pub shade: f32,
    pub atlas_uv: [f32; 2],
    pub local_uv: [f32; 2],
    pub hurt_flash: f32, // 0.0 = normal, > 0.0 = tintura vermelha de dano
}

pub struct ChunkMesh {
    pub vertices: Vec<Vertex>,
    pub indices: Vec<u32>,
}

struct FaceDef {
    face: BlockFace,
    normal: [i32; 3],
    corners: [[f32; 3]; 4],
    shade: f32,
}

const FACES: [FaceDef; 6] = [
    FaceDef {
        face: BlockFace::Top,
        normal: [0, 1, 0],
        corners: [
            [0.0, 1.0, 1.0],
            [1.0, 1.0, 1.0],
            [1.0, 1.0, 0.0],
            [0.0, 1.0, 0.0],
        ],
        shade: 1.0,
    },
    FaceDef {
        face: BlockFace::Bottom,
        normal: [0, -1, 0],
        corners: [
            [0.0, 0.0, 0.0],
            [1.0, 0.0, 0.0],
            [1.0, 0.0, 1.0],
            [0.0, 0.0, 1.0],
        ],
        shade: 0.5,
    },
    FaceDef {
        face: BlockFace::North,
        normal: [0, 0, -1],
        corners: [
            [1.0, 0.0, 0.0],
            [0.0, 0.0, 0.0],
            [0.0, 1.0, 0.0],
            [1.0, 1.0, 0.0],
        ],
        shade: 0.8,
    },
    FaceDef {
        face: BlockFace::South,
        normal: [0, 0, 1],
        corners: [
            [0.0, 0.0, 1.0],
            [1.0, 0.0, 1.0],
            [1.0, 1.0, 1.0],
            [0.0, 1.0, 1.0],
        ],
        shade: 0.8,
    },
    FaceDef {
        face: BlockFace::West,
        normal: [-1, 0, 0],
        corners: [
            [0.0, 0.0, 0.0],
            [0.0, 0.0, 1.0],
            [0.0, 1.0, 1.0],
            [0.0, 1.0, 0.0],
        ],
        shade: 0.65,
    },
    FaceDef {
        face: BlockFace::East,
        normal: [1, 0, 0],
        corners: [
            [1.0, 0.0, 1.0],
            [1.0, 0.0, 0.0],
            [1.0, 1.0, 0.0],
            [1.0, 1.0, 1.0],
        ],
        shade: 0.65,
    },
];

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

                for face_def in &FACES {
                    let nx = wx + face_def.normal[0];
                    let ny = wy + face_def.normal[1];
                    let nz = wz + face_def.normal[2];

                    if !world.get_block(nx, ny, nz).is_solid() {
                        let start_idx = vertices.len() as u32;
                        let uv_rect = uv_provider.get_uv(block, face_def.face);

                        // Atenção: em OpenGL o topo da imagem .png (v_min) corresponde ao topo do bloco (Y=1.0)
                        let face_atlas_uvs = [
                            [uv_rect.u_min, uv_rect.v_max],
                            [uv_rect.u_max, uv_rect.v_max],
                            [uv_rect.u_max, uv_rect.v_min],
                            [uv_rect.u_min, uv_rect.v_min],
                        ];

                        for i in 0..4 {
                            vertices.push(Vertex {
                                position: [
                                    wx as f32 + face_def.corners[i][0],
                                    wy as f32 + face_def.corners[i][1],
                                    wz as f32 + face_def.corners[i][2],
                                ],
                                shade: face_def.shade,
                                atlas_uv: face_atlas_uvs[i],
                                local_uv: LOCAL_UVS[i],
                                hurt_flash: 0.0,
                            });
                        }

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

    ChunkMesh { vertices, indices }
}
