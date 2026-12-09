mod build_chunk_mesh;
mod sample_corner_lighting;

pub use build_chunk_mesh::build_chunk_mesh;

use crate::domain::texture_atlas::BlockFace;

#[repr(C)]
#[derive(Debug, Clone, Copy)]
pub struct Vertex {
    pub position: [f32; 3],
    pub shade: f32,
    pub atlas_uv: [f32; 2],
    pub local_uv: [f32; 2],
    pub hurt_flash: f32,      // 0.0 = normal, > 0.0 = tintura vermelha de dano
    pub sky_light: f32,       // 0.0..=1.0 = luz solar amostrada no mundo
    pub tint_color: [f32; 3], // Multiplicador RGB de bioma (1.0 = sem tintura)
}

pub struct ChunkMesh {
    pub vertices: Vec<Vertex>,
    pub indices: Vec<u32>,
}

pub(super) struct FaceDef {
    pub(super) face: BlockFace,
    pub(super) normal: [i32; 3],
    pub(super) corners: [[f32; 3]; 4],
    pub(super) shade: f32,
}

pub(super) const FACES: [FaceDef; 6] = [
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
pub(super) const AO_CURVE: [f32; 4] = [0.55, 0.70, 0.85, 1.0];
