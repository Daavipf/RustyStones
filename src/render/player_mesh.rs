use crate::math::Vec3;
use crate::render::{ChunkMesh, Vertex};

pub struct PlayerMesh {
    pub mesh: ChunkMesh,
}

impl PlayerMesh {
    pub fn build(half_width: f32, height: f32) -> Self {
        let mut vertices = Vec::with_capacity(24);
        let mut indices = Vec::with_capacity(36);

        let w = half_width * 0.9;
        let min = [-w, 0.0, -w];
        let max = [w, height, w];
        let base_color = [0.85, 0.35, 0.25];
        // Tile 0 do atlas é branco sólido
        let uv = [0.02, 0.02];

        let faces: [([[f32; 3]; 4], f32); 6] = [
            // +Y
            (
                [
                    [min[0], max[1], max[2]],
                    [max[0], max[1], max[2]],
                    [max[0], max[1], min[2]],
                    [min[0], max[1], min[2]],
                ],
                1.0,
            ),
            // -Y
            (
                [
                    [min[0], min[1], min[2]],
                    [max[0], min[1], min[2]],
                    [max[0], min[1], max[2]],
                    [min[0], min[1], max[2]],
                ],
                0.5,
            ),
            // +X
            (
                [
                    [max[0], min[1], max[2]],
                    [max[0], min[1], min[2]],
                    [max[0], max[1], min[2]],
                    [max[0], max[1], max[2]],
                ],
                0.8,
            ),
            // -X
            (
                [
                    [min[0], min[1], min[2]],
                    [min[0], min[1], max[2]],
                    [min[0], max[1], max[2]],
                    [min[0], max[1], min[2]],
                ],
                0.8,
            ),
            // +Z
            (
                [
                    [min[0], min[1], max[2]],
                    [max[0], min[1], max[2]],
                    [max[0], max[1], max[2]],
                    [min[0], max[1], max[2]],
                ],
                0.7,
            ),
            // -Z
            (
                [
                    [max[0], min[1], min[2]],
                    [min[0], min[1], min[2]],
                    [min[0], max[1], min[2]],
                    [max[0], max[1], min[2]],
                ],
                0.7,
            ),
        ];

        for (corners, shade) in faces {
            let start = vertices.len() as u32;
            for c in corners {
                vertices.push(Vertex {
                    pos: c,
                    uv,
                    tint: base_color,
                    light: shade,
                });
            }
            indices.extend_from_slice(&[start, start + 1, start + 2, start + 2, start + 3, start]);
        }

        Self {
            mesh: ChunkMesh::from_buffers(&vertices, &indices),
        }
    }

    pub fn draw_at(&self, pos: Vec3, yaw_deg: f32, scale_y: f32) -> [f32; 16] {
        let rad = (-yaw_deg + 90.0).to_radians();
        let (s, c) = rad.sin_cos();
        [
            c, 0.0, -s, 0.0, 0.0, scale_y, 0.0, 0.0, s, 0.0, c, 0.0, pos.x, pos.y, pos.z, 1.0,
        ]
    }
}
