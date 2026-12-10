use crate::render::{ChunkMesh, TextureAtlas, Vertex};

use super::block::BlockId;
use super::chunk::{Chunk, CHUNK_HEIGHT, CHUNK_SIZE};
use super::lighting::compute_vertex_light;
use super::world::VoxelWorld;

struct FaceDef {
    normal: [i32; 3],
    corners: [[f32; 3]; 4],
    /// Direções tangenciais [t1, t2] para os 4 cantos da face usadas no AO e skylight suave.
    corner_tangents: [([i32; 3], [i32; 3]); 4],
    shade: f32,
}

const FACES: [FaceDef; 6] = [
    // 0: +Y Top
    FaceDef {
        normal: [0, 1, 0],
        corners: [
            [0.0, 1.0, 1.0],
            [1.0, 1.0, 1.0],
            [1.0, 1.0, 0.0],
            [0.0, 1.0, 0.0],
        ],
        corner_tangents: [
            ([-1, 0, 0], [0, 0, 1]),
            ([1, 0, 0], [0, 0, 1]),
            ([1, 0, 0], [0, 0, -1]),
            ([-1, 0, 0], [0, 0, -1]),
        ],
        shade: 1.00,
    },
    // 1: -Y Bottom
    FaceDef {
        normal: [0, -1, 0],
        corners: [
            [0.0, 0.0, 0.0],
            [1.0, 0.0, 0.0],
            [1.0, 0.0, 1.0],
            [0.0, 0.0, 1.0],
        ],
        corner_tangents: [
            ([-1, 0, 0], [0, 0, -1]),
            ([1, 0, 0], [0, 0, -1]),
            ([1, 0, 0], [0, 0, 1]),
            ([-1, 0, 0], [0, 0, 1]),
        ],
        shade: 0.50,
    },
    // 2: +X Right
    FaceDef {
        normal: [1, 0, 0],
        corners: [
            [1.0, 0.0, 1.0],
            [1.0, 0.0, 0.0],
            [1.0, 1.0, 0.0],
            [1.0, 1.0, 1.0],
        ],
        corner_tangents: [
            ([0, -1, 0], [0, 0, 1]),
            ([0, -1, 0], [0, 0, -1]),
            ([0, 1, 0], [0, 0, -1]),
            ([0, 1, 0], [0, 0, 1]),
        ],
        shade: 0.80,
    },
    // 3: -X Left
    FaceDef {
        normal: [-1, 0, 0],
        corners: [
            [0.0, 0.0, 0.0],
            [0.0, 0.0, 1.0],
            [0.0, 1.0, 1.0],
            [0.0, 1.0, 0.0],
        ],
        corner_tangents: [
            ([0, -1, 0], [0, 0, -1]),
            ([0, -1, 0], [0, 0, 1]),
            ([0, 1, 0], [0, 0, 1]),
            ([0, 1, 0], [0, 0, -1]),
        ],
        shade: 0.80,
    },
    // 4: +Z Front
    FaceDef {
        normal: [0, 0, 1],
        corners: [
            [0.0, 0.0, 1.0],
            [1.0, 0.0, 1.0],
            [1.0, 1.0, 1.0],
            [0.0, 1.0, 1.0],
        ],
        corner_tangents: [
            ([-1, 0, 0], [0, -1, 0]),
            ([1, 0, 0], [0, -1, 0]),
            ([1, 0, 0], [0, 1, 0]),
            ([-1, 0, 0], [0, 1, 0]),
        ],
        shade: 0.72,
    },
    // 5: -Z Back
    FaceDef {
        normal: [0, 0, -1],
        corners: [
            [1.0, 0.0, 0.0],
            [0.0, 0.0, 0.0],
            [0.0, 1.0, 0.0],
            [1.0, 1.0, 0.0],
        ],
        corner_tangents: [
            ([1, 0, 0], [0, -1, 0]),
            ([-1, 0, 0], [0, -1, 0]),
            ([-1, 0, 0], [0, 1, 0]),
            ([1, 0, 0], [0, 1, 0]),
        ],
        shade: 0.72,
    },
];

pub fn build_chunk_mesh(chunk: &Chunk, world: &VoxelWorld) -> ChunkMesh {
    let mut vertices = Vec::with_capacity(4096);
    let mut indices = Vec::with_capacity(6144);

    let wx_base = chunk.coord.x * CHUNK_SIZE as i32;
    let wz_base = chunk.coord.z * CHUNK_SIZE as i32;
    let ox = wx_base as f32;
    let oz = wz_base as f32;

    for y in 0..CHUNK_HEIGHT {
        for z in 0..CHUNK_SIZE {
            for x in 0..CHUNK_SIZE {
                let block = chunk.get(x, y, z);
                if block == BlockId::Air {
                    continue;
                }

                let wx = wx_base + x as i32;
                let wy = y as i32;
                let wz = wz_base + z as i32;

                for (face_idx, face) in FACES.iter().enumerate() {
                    let nx = x as i32 + face.normal[0];
                    let ny = wy + face.normal[1];
                    let nz = z as i32 + face.normal[2];

                    let neighbor = if ny < 0 || ny >= CHUNK_HEIGHT as i32 {
                        BlockId::Air
                    } else if nx >= 0 && nx < CHUNK_SIZE as i32 && nz >= 0 && nz < CHUNK_SIZE as i32
                    {
                        chunk.get(nx as usize, ny as usize, nz as usize)
                    } else {
                        world.get_block(wx + face.normal[0], ny, wz + face.normal[2])
                    };

                    if neighbor.is_opaque() || (neighbor == block && block.def().transparent) {
                        continue;
                    }

                    let tile = block.face_tile(face_idx);
                    let uvs = TextureAtlas::tile_uvs(tile);
                    let tint = block.face_tint(face_idx, wx as f32, wz as f32);
                    let face_voxel = [wx + face.normal[0], ny, wz + face.normal[2]];

                    let start_idx = vertices.len() as u32;
                    let mut corner_lights = [1.0f32; 4];

                    for i in 0..4 {
                        let c = face.corners[i];
                        let (t1, t2) = face.corner_tangents[i];
                        let v_light = compute_vertex_light(world, face_voxel, t1, t2) * face.shade;
                        corner_lights[i] = v_light;

                        vertices.push(Vertex {
                            pos: [ox + x as f32 + c[0], y as f32 + c[1], oz + z as f32 + c[2]],
                            uv: uvs[i],
                            tint,
                            light: v_light,
                        });
                    }

                    // Flip de diagonal para evitar artefatos de interpolação em quads com AO assimétrico
                    if corner_lights[0] + corner_lights[2] > corner_lights[1] + corner_lights[3] {
                        indices.extend_from_slice(&[
                            start_idx,
                            start_idx + 1,
                            start_idx + 2,
                            start_idx + 2,
                            start_idx + 3,
                            start_idx,
                        ]);
                    } else {
                        indices.extend_from_slice(&[
                            start_idx + 1,
                            start_idx + 2,
                            start_idx + 3,
                            start_idx + 3,
                            start_idx,
                            start_idx + 1,
                        ]);
                    }
                }
            }
        }
    }

    ChunkMesh::from_buffers(&vertices, &indices)
}
