use std::mem::size_of;

use super::shader::ShaderProgram;

const OVERLAY_VERT: &str = r#"
#version 330 core
layout (location = 0) in vec3 aPos;
layout (location = 1) in vec3 aColor;

out vec3 vColor;
uniform mat4 uViewProj;
uniform mat4 uModel;

void main() {
    vColor = aColor;
    gl_Position = uViewProj * uModel * vec4(aPos, 1.0);
}
"#;

const OVERLAY_FRAG: &str = r#"
#version 330 core
in vec3 vColor;
out vec4 FragColor;

void main() {
    FragColor = vec4(vColor, 1.0);
}
"#;

const IDENTITY_MAT4: [f32; 16] = [
    1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 1.0,
];

#[repr(C)]
#[derive(Copy, Clone)]
struct LineVertex {
    pos: [f32; 3],
    color: [f32; 3],
}

pub struct OverlayRenderer {
    shader: ShaderProgram,
    vao: u32,
    vbo: u32,
}

impl OverlayRenderer {
    pub fn new() -> Self {
        let shader = ShaderProgram::new(OVERLAY_VERT, OVERLAY_FRAG);
        let mut vao = 0;
        let mut vbo = 0;

        unsafe {
            gl::GenVertexArrays(1, &mut vao);
            gl::GenBuffers(1, &mut vbo);

            gl::BindVertexArray(vao);
            gl::BindBuffer(gl::ARRAY_BUFFER, vbo);
            gl::BufferData(
                gl::ARRAY_BUFFER,
                (128 * size_of::<LineVertex>()) as isize,
                std::ptr::null(),
                gl::DYNAMIC_DRAW,
            );

            let stride = size_of::<LineVertex>() as i32;
            gl::EnableVertexAttribArray(0);
            gl::VertexAttribPointer(0, 3, gl::FLOAT, gl::FALSE, stride, std::ptr::null());

            gl::EnableVertexAttribArray(1);
            gl::VertexAttribPointer(
                1,
                3,
                gl::FLOAT,
                gl::FALSE,
                stride,
                (3 * size_of::<f32>()) as *const _,
            );

            gl::BindVertexArray(0);
        }

        Self { shader, vao, vbo }
    }

    pub fn draw_block_selection(&self, view_proj: &[f32; 16], block_pos: [i32; 3], progress: f32) {
        let mut verts = Vec::with_capacity(96);
        let pad = 0.004;
        let min = [
            block_pos[0] as f32 - pad,
            block_pos[1] as f32 - pad,
            block_pos[2] as f32 - pad,
        ];
        let max = [
            block_pos[0] as f32 + 1.0 + pad,
            block_pos[1] as f32 + 1.0 + pad,
            block_pos[2] as f32 + 1.0 + pad,
        ];

        // 1. Contorno wireframe do bloco selecionado
        let outline_color = [0.08, 0.08, 0.08];
        Self::push_wire_box(&mut verts, min, max, outline_color);

        // 2. Rachaduras progressivas nas 6 faces (0 a 7 estágios)
        let stage = (progress.clamp(0.0, 0.999) * 8.0) as usize;
        if progress > 0.0 {
            let crack_color = [0.05, 0.03, 0.02];
            Self::push_cracks(&mut verts, min, max, stage + 1, crack_color);
        }

        self.shader.bind();
        self.shader.set_mat4("uViewProj", view_proj);
        self.shader.set_mat4("uModel", &IDENTITY_MAT4);

        unsafe {
            gl::BindVertexArray(self.vao);
            gl::BindBuffer(gl::ARRAY_BUFFER, self.vbo);
            gl::BufferSubData(
                gl::ARRAY_BUFFER,
                0,
                (verts.len() * size_of::<LineVertex>()) as isize,
                verts.as_ptr() as *const _,
            );
            gl::LineWidth(2.0);
            gl::DrawArrays(gl::LINES, 0, verts.len() as i32);
            gl::LineWidth(1.0);
            gl::BindVertexArray(0);
        }
    }

    pub fn draw_crosshair(&self, aspect: f32) {
        let size_y = 0.025;
        let size_x = size_y / aspect.max(0.1);
        let color = [0.95, 0.95, 0.95];

        let verts = [
            LineVertex {
                pos: [-size_x, 0.0, 0.0],
                color,
            },
            LineVertex {
                pos: [size_x, 0.0, 0.0],
                color,
            },
            LineVertex {
                pos: [0.0, -size_y, 0.0],
                color,
            },
            LineVertex {
                pos: [0.0, size_y, 0.0],
                color,
            },
        ];

        self.shader.bind();
        self.shader.set_mat4("uViewProj", &IDENTITY_MAT4);
        self.shader.set_mat4("uModel", &IDENTITY_MAT4);

        unsafe {
            gl::Disable(gl::DEPTH_TEST);
            gl::BindVertexArray(self.vao);
            gl::BindBuffer(gl::ARRAY_BUFFER, self.vbo);
            gl::BufferSubData(
                gl::ARRAY_BUFFER,
                0,
                (verts.len() * size_of::<LineVertex>()) as isize,
                verts.as_ptr() as *const _,
            );
            gl::LineWidth(2.0);
            gl::DrawArrays(gl::LINES, 0, verts.len() as i32);
            gl::LineWidth(1.0);
            gl::BindVertexArray(0);
            gl::Enable(gl::DEPTH_TEST);
        }
    }

    fn push_wire_box(verts: &mut Vec<LineVertex>, min: [f32; 3], max: [f32; 3], color: [f32; 3]) {
        let c = [
            [min[0], min[1], min[2]],
            [max[0], min[1], min[2]],
            [max[0], max[1], min[2]],
            [min[0], max[1], min[2]],
            [min[0], min[1], max[2]],
            [max[0], min[1], max[2]],
            [max[0], max[1], max[2]],
            [min[0], max[1], max[2]],
        ];
        let edges = [
            (0, 1),
            (1, 2),
            (2, 3),
            (3, 0),
            (4, 5),
            (5, 6),
            (6, 7),
            (7, 4),
            (0, 4),
            (1, 5),
            (2, 6),
            (3, 7),
        ];
        for (a, b) in edges {
            verts.push(LineVertex { pos: c[a], color });
            verts.push(LineVertex { pos: c[b], color });
        }
    }

    fn push_cracks(
        verts: &mut Vec<LineVertex>,
        min: [f32; 3],
        max: [f32; 3],
        stages: usize,
        color: [f32; 3],
    ) {
        let cx = (min[0] + max[0]) * 0.5;
        let cy = (min[1] + max[1]) * 0.5;
        let cz = (min[2] + max[2]) * 0.5;
        let r = ((stages as f32) / 8.0) * 0.48;

        // Padrão radial de fissuras sobre as 6 faces do bloco
        let offsets: [(f32, f32); 8] = [
            (-1.0, -1.0),
            (1.0, 1.0),
            (-1.0, 1.0),
            (1.0, -1.0),
            (0.0, 1.0),
            (0.0, -1.0),
            (1.0, 0.0),
            (-1.0, 0.0),
        ];

        for &(ox, oy) in offsets.iter().take(stages.min(8)) {
            let dx = ox * r;
            let dy = oy * r;
            // +Y e -Y
            verts.push(LineVertex {
                pos: [cx, max[1], cz],
                color,
            });
            verts.push(LineVertex {
                pos: [cx + dx, max[1], cz + dy],
                color,
            });
            verts.push(LineVertex {
                pos: [cx, min[1], cz],
                color,
            });
            verts.push(LineVertex {
                pos: [cx + dx, min[1], cz + dy],
                color,
            });
            // +X e -X
            verts.push(LineVertex {
                pos: [max[0], cy, cz],
                color,
            });
            verts.push(LineVertex {
                pos: [max[0], cy + dy, cz + dx],
                color,
            });
            verts.push(LineVertex {
                pos: [min[0], cy, cz],
                color,
            });
            verts.push(LineVertex {
                pos: [min[0], cy + dy, cz + dx],
                color,
            });
            // +Z e -Z
            verts.push(LineVertex {
                pos: [cx, cy, max[2]],
                color,
            });
            verts.push(LineVertex {
                pos: [cx + dx, cy + dy, max[2]],
                color,
            });
            verts.push(LineVertex {
                pos: [cx, cy, min[2]],
                color,
            });
            verts.push(LineVertex {
                pos: [cx + dx, cy + dy, min[2]],
                color,
            });
        }
    }
}

impl Drop for OverlayRenderer {
    fn drop(&mut self) {
        unsafe {
            gl::DeleteBuffers(1, &self.vbo);
            gl::DeleteVertexArrays(1, &self.vao);
        }
    }
}
