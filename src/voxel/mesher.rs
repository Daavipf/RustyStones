use crate::render::{ChunkMesh, Vertex};

use super::block::BlockId;
use super::chunk::{Chunk, CHUNK_HEIGHT, CHUNK_SIZE};
use super::world::VoxelWorld;

struct FaceDef {
    normal: [i32; 3],
    corners: [[f32; 3]; 4],
    shade: f32,
}

const FACES: [FaceDef; 6] = [
    // +Y Top
    FaceDef {
        normal: [0, 1, 0],
        corners: [
            [0.0, 1.0, 1.0],
            [1.0, 1.0, 1.0],
            [1.0, 1.0, 0.0],
            [0.0, 1.0, 0.0],
        ],
        shade: 1.00,
    },
    // -Y Bottom
    FaceDef {
        normal: [0, -1, 0],
        corners: [
            [0.0, 0.0, 0.0],
            [1.0, 0.0, 0.0],
            [1.0, 0.0, 1.0],
            [0.0, 0.0, 1.0],
        ],
        shade: 0.50,
    },
    // +X Right
    FaceDef {
        normal: [1, 0, 0],
        corners: [
            [1.0, 0.0, 1.0],
            [1.0, 0.0, 0.0],
            [1.0, 1.0, 0.0],
            [1.0, 1.0, 1.0],
        ],
        shade: 0.80,
    },
    // -X Left
    FaceDef {
        normal: [-1, 0, 0],
        corners: [
            [0.0, 0.0, 0.0],
            [0.0, 0.0, 1.0],
            [0.0, 1.0, 1.0],
            [0.0, 1.0, 0.0],
        ],
        shade: 0.80,
    },
    // +Z Front
    FaceDef {
        normal: [0, 0, 1],
        corners: [
            [0.0, 0.0, 1.0],
            [1.0, 0.0, 1.0],
            [1.0, 1.0, 1.0],
            [0.0, 1.0, 1.0],
        ],
        shade: 0.70,
    },
    // -Z Back
    FaceDef {
        normal: [0, 0, -1],
        corners: [
            [1.0, 0.0, 0.0],
            [0.0, 0.0, 0.0],
            [0.0, 1.0, 0.0],
            [1.0, 1.0, 0.0],
        ],
        shade: 0.70,
    },
];

pub fn build_chunk_mesh(chunk: &Chunk, world: &VoxelWorld) -> ChunkMesh {
    let mut vertices = Vec::with_capacity(4096);
    let mut indices = Vec::with_capacity(6144);

    let ox = (chunk.coord.x * CHUNK_SIZE as i32) as f32;
    let oz = (chunk.coord.z * CHUNK_SIZE as i32) as f32;

    for y in 0..CHUNK_HEIGHT {
        for z in 0..CHUNK_SIZE {
            for x in 0..CHUNK_SIZE {
                let block = chunk.get(x, y, z);
                if block == BlockId::Air {
                    continue;
                }

                let base = block.base_color();

                for face in &FACES {
                    let nx = x as i32 + face.normal[0];
                    let ny = y as i32 + face.normal[1];
                    let nz = z as i32 + face.normal[2];

                    let neighbor = if ny < 0 || ny >= CHUNK_HEIGHT as i32 {
                        BlockId::Air
                    } else if nx >= 0 && nx < CHUNK_SIZE as i32 && nz >= 0 && nz < CHUNK_SIZE as i32
                    {
                        chunk.get(nx as usize, ny as usize, nz as usize)
                    } else {
                        let wx = chunk.coord.x * CHUNK_SIZE as i32 + nx;
                        let wz = chunk.coord.z * CHUNK_SIZE as i32 + nz;
                        world.get_block(wx, ny, wz)
                    };

                    if neighbor.is_opaque() || (neighbor == block && block.def().transparent) {
                        continue;
                    }

                    let color = [
                        base[0] * face.shade,
                        base[1] * face.shade,
                        base[2] * face.shade,
                    ];

                    let start_idx = vertices.len() as u32;
                    for c in &face.corners {
                        vertices.push(Vertex {
                            pos: [ox + x as f32 + c[0], y as f32 + c[1], oz + z as f32 + c[2]],
                            color,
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

    ChunkMesh::from_buffers(&vertices, &indices)
}
