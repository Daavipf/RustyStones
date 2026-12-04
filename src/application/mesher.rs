use crate::domain::chunk::{Chunk, CHUNK_DEPTH, CHUNK_HEIGHT, CHUNK_WIDTH};
use crate::domain::ports::WorldAccess;

#[repr(C)]
#[derive(Debug, Clone, Copy)]
pub struct Vertex {
    pub position: [f32; 3],
    pub color: [f32; 3],
    pub uv: [f32; 2],
}

pub struct ChunkMesh {
    pub vertices: Vec<Vertex>,
    pub indices: Vec<u32>,
}

struct FaceDef {
    normal: [i32; 3],
    corners: [[f32; 3]; 4],
    shade: f32,
}

const FACES: [FaceDef; 6] = [
    // Topo (+Y)
    FaceDef {
        normal: [0, 1, 0],
        corners: [
            [0.0, 1.0, 1.0],
            [1.0, 1.0, 1.0],
            [1.0, 1.0, 0.0],
            [0.0, 1.0, 0.0],
        ],
        shade: 1.0,
    },
    // Base (-Y)
    FaceDef {
        normal: [0, -1, 0],
        corners: [
            [0.0, 0.0, 0.0],
            [1.0, 0.0, 0.0],
            [1.0, 0.0, 1.0],
            [0.0, 0.0, 1.0],
        ],
        shade: 0.5,
    },
    // Norte (-Z)
    FaceDef {
        normal: [0, 0, -1],
        corners: [
            [1.0, 0.0, 0.0],
            [0.0, 0.0, 0.0],
            [0.0, 1.0, 0.0],
            [1.0, 1.0, 0.0],
        ],
        shade: 0.8,
    },
    // Sul (+Z)
    FaceDef {
        normal: [0, 0, 1],
        corners: [
            [0.0, 0.0, 1.0],
            [1.0, 0.0, 1.0],
            [1.0, 1.0, 1.0],
            [0.0, 1.0, 1.0],
        ],
        shade: 0.8,
    },
    // Oeste (-X)
    FaceDef {
        normal: [-1, 0, 0],
        corners: [
            [0.0, 0.0, 0.0],
            [0.0, 0.0, 1.0],
            [0.0, 1.0, 1.0],
            [0.0, 1.0, 0.0],
        ],
        shade: 0.65,
    },
    // Leste (+X)
    FaceDef {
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

pub fn build_chunk_mesh(chunk: &Chunk, world: &impl WorldAccess) -> ChunkMesh {
    let mut vertices = Vec::with_capacity(2048);
    let mut indices = Vec::with_capacity(3072);

    let base_wx = chunk.coord.x * CHUNK_WIDTH as i32;
    let base_wz = chunk.coord.z * CHUNK_DEPTH as i32;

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
                let base_color = block.color();

                for face in &FACES {
                    let nx = wx + face.normal[0];
                    let ny = wy + face.normal[1];
                    let nz = wz + face.normal[2];

                    if !world.get_block(nx, ny, nz).is_solid() {
                        let start_idx = vertices.len() as u32;
                        let shaded = [
                            base_color[0] * face.shade,
                            base_color[1] * face.shade,
                            base_color[2] * face.shade,
                        ];

                        const FACE_UVS: [[f32; 2]; 4] =
                            [[0.0, 0.0], [1.0, 0.0], [1.0, 1.0], [0.0, 1.0]];

                        for (corner, uv) in face.corners.iter().zip(FACE_UVS.iter()) {
                            vertices.push(Vertex {
                                position: [
                                    wx as f32 + corner[0],
                                    wy as f32 + corner[1],
                                    wz as f32 + corner[2],
                                ],
                                color: shaded,
                                uv: *uv,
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
