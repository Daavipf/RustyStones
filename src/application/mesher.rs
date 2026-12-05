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
    pub sky_light: f32,  // 0.0..=1.0 = luz solar amostrada no mundo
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

/// Curva de atenuação de Ambient Occlusion (0 = totalmente ocluído, 3 = totalmente aberto).
const AO_CURVE: [f32; 4] = [0.55, 0.70, 0.85, 1.0];

/// Calcula `(ao_factor, smooth_sky_light)` para um canto específico de uma face,
/// amostrando os 4 voxels no plano adjacente na direção da normal (`(nx, ny, nz)`).
#[inline]
fn sample_corner_lighting(
    world: &impl WorldAccess,
    nx: i32,
    ny: i32,
    nz: i32,
    normal: [i32; 3],
    corner: [f32; 3],
) -> (f32, f32) {
    // Direções tangentes (-1 ou +1) apontando para o canto nos dois eixos perpendiculares à normal
    let mut tangent_a = [0i32; 3];
    let mut tangent_b = [0i32; 3];
    let mut axis_idx = 0;

    for axis in 0..3 {
        if normal[axis] == 0 {
            let sign = if corner[axis] > 0.5 { 1 } else { -1 };
            if axis_idx == 0 {
                tangent_a[axis] = sign;
                axis_idx = 1;
            } else {
                tangent_b[axis] = sign;
            }
        }
    }

    let s1_pos = [nx + tangent_a[0], ny + tangent_a[1], nz + tangent_a[2]];
    let s2_pos = [nx + tangent_b[0], ny + tangent_b[1], nz + tangent_b[2]];
    let c_pos = [
        nx + tangent_a[0] + tangent_b[0],
        ny + tangent_a[1] + tangent_b[1],
        nz + tangent_a[2] + tangent_b[2],
    ];

    let s1_opaque = world.get_block(s1_pos[0], s1_pos[1], s1_pos[2]).is_opaque();
    let s2_opaque = world.get_block(s2_pos[0], s2_pos[1], s2_pos[2]).is_opaque();
    let c_opaque = world.get_block(c_pos[0], c_pos[1], c_pos[2]).is_opaque();

    let ao_level = if s1_opaque && s2_opaque {
        0
    } else {
        3 - (s1_opaque as usize + s2_opaque as usize + c_opaque as usize)
    };

    // Smooth skylight: média dos vizinhos abertos no plano da face
    let center_light = world.get_sky_light(nx, ny, nz) as f32;
    let mut light_sum = center_light;
    let mut sample_count = 1.0;

    if !s1_opaque {
        light_sum += world.get_sky_light(s1_pos[0], s1_pos[1], s1_pos[2]) as f32;
        sample_count += 1.0;
    }
    if !s2_opaque {
        light_sum += world.get_sky_light(s2_pos[0], s2_pos[1], s2_pos[2]) as f32;
        sample_count += 1.0;
    }
    // Só inclui o voxel diagonal se a luz não estiver bloqueada pelos dois lados ortogonais
    if !(s1_opaque && s2_opaque) && !c_opaque {
        light_sum += world.get_sky_light(c_pos[0], c_pos[1], c_pos[2]) as f32;
        sample_count += 1.0;
    }

    let normalized_sky = ((light_sum / sample_count) / 15.0).clamp(0.0, 1.0);
    (AO_CURVE[ao_level], normalized_sky)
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
