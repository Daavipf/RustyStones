use glam::{IVec3, Mat4};
use glow::HasContext;
use image::{ImageBuffer, Rgba, RgbaImage};

use crate::domain::block_breaking::{crack_stage, BREAK_STAGES};
use crate::infrastructure::texture_loader::upload_rgba_texture_nearest;

use super::gl_utils::link_program;

/// Resolução de cada estágio de rachadura (pixels).
const CRACK_TILE: u32 = 16;
/// Folga do cubo em torno do bloco para evitar z-fighting com as faces do terreno.
const INFLATE: f32 = 0.002;
const VERTEX_COUNT: i32 = 36;

const CRACK_VERTEX_SHADER: &str = r#"#version 330 core
layout (location = 0) in vec3 a_pos;
layout (location = 1) in vec2 a_uv;

uniform mat4 u_mvp;
// x = deslocamento U do estágio atual na faixa, y = largura U de um estágio
uniform vec2 u_stage_uv;

out vec2 v_uv;

void main() {
    gl_Position = u_mvp * vec4(a_pos, 1.0);
    v_uv = vec2(u_stage_uv.x + a_uv.x * u_stage_uv.y, a_uv.y);
}
"#;

const CRACK_FRAGMENT_SHADER: &str = r#"#version 330 core
in vec2 v_uv;

uniform sampler2D u_crack;

out vec4 frag_color;

void main() {
    vec4 texel = texture(u_crack, v_uv);
    if (texel.a < 0.02) {
        discard;
    }
    frag_color = texel;
}
"#;

/// Hash inteiro determinístico normalizado para `0.0..=1.0`.
#[inline]
fn hash01(x: u32, y: u32, seed: u32) -> f32 {
    let mut h = x.wrapping_mul(0x27D4_EB2D) ^ y.wrapping_mul(0x1656_67B1) ^ seed;
    h ^= h >> 15;
    h = h.wrapping_mul(0x2C1B_3C6D);
    h ^= h >> 12;
    h = h.wrapping_mul(0x297A_2D39);
    h ^= h >> 15;
    (h & 0xFFFF) as f32 / 65_535.0
}

/// Gera a faixa horizontal `BREAK_STAGES * CRACK_TILE` x `CRACK_TILE` com os estágios de rachadura.
/// Cada pixel recebe um "rank" fixo; um estágio mostra os pixels cujo rank está abaixo do limiar,
/// logo os estágios são cumulativos (cada um contém todos os pixels do anterior).
fn generate_crack_strip() -> RgbaImage {
    let mut img: RgbaImage =
        ImageBuffer::from_pixel(CRACK_TILE * BREAK_STAGES, CRACK_TILE, Rgba([0, 0, 0, 0]));
    let half = CRACK_TILE as f32 * 0.5;

    for stage in 0..BREAK_STAGES {
        let threshold = (stage + 1) as f32 / BREAK_STAGES as f32 * 0.5 + 0.02;
        for y in 0..CRACK_TILE {
            for x in 0..CRACK_TILE {
                let dx = (x as f32 + 0.5 - half) / half;
                let dy = (y as f32 + 0.5 - half) / half;
                let radial =
                    ((dx * dx + dy * dy).sqrt() / std::f32::consts::SQRT_2).clamp(0.0, 1.0);
                // Rachaduras nascem perto do centro e se espalham para as bordas
                let rank = hash01(x, y, 0x9E37) * 0.7 + radial * 0.3;
                if rank < threshold {
                    let grain = hash01(x, y, 0x85EB);
                    let alpha = (110.0 + grain * 80.0) as u8;
                    img.put_pixel(stage * CRACK_TILE + x, y, Rgba([16, 12, 10, alpha]));
                }
            }
        }
    }
    img
}

/// Vértices `[x, y, z, u, v]` de um cubo unitário levemente inflado (36 vértices, sem EBO).
fn build_cube_vertices() -> Vec<f32> {
    let (lo, hi) = (-INFLATE, 1.0 + INFLATE);
    let faces: [[[f32; 3]; 4]; 6] = [
        [[lo, hi, hi], [hi, hi, hi], [hi, hi, lo], [lo, hi, lo]], // +Y
        [[lo, lo, lo], [hi, lo, lo], [hi, lo, hi], [lo, lo, hi]], // -Y
        [[hi, lo, lo], [lo, lo, lo], [lo, hi, lo], [hi, hi, lo]], // -Z
        [[lo, lo, hi], [hi, lo, hi], [hi, hi, hi], [lo, hi, hi]], // +Z
        [[lo, lo, lo], [lo, lo, hi], [lo, hi, hi], [lo, hi, lo]], // -X
        [[hi, lo, hi], [hi, lo, lo], [hi, hi, lo], [hi, hi, hi]], // +X
    ];
    const UVS: [[f32; 2]; 4] = [[0.0, 0.0], [1.0, 0.0], [1.0, 1.0], [0.0, 1.0]];
    const TRI_ORDER: [usize; 6] = [0, 1, 2, 2, 3, 0];

    let mut data = Vec::with_capacity(VERTEX_COUNT as usize * 5);
    for corners in &faces {
        for &i in &TRI_ORDER {
            data.extend_from_slice(&corners[i]);
            data.extend_from_slice(&UVS[i]);
        }
    }
    data
}

/// Sobreposição de rachaduras desenhada sobre o bloco em quebra.
/// Custo: 1 draw call de 36 vértices, apenas enquanto há progresso a mostrar.
pub struct BreakOverlay {
    program: glow::Program,
    u_mvp_loc: Option<glow::UniformLocation>,
    u_stage_uv_loc: Option<glow::UniformLocation>,
    u_crack_loc: Option<glow::UniformLocation>,
    vao: glow::VertexArray,
    #[allow(dead_code)]
    vbo: glow::Buffer,
    texture: glow::Texture,
}

impl BreakOverlay {
    pub unsafe fn new(gl: &glow::Context) -> Result<Self, String> {
        let program = link_program(gl, CRACK_VERTEX_SHADER, CRACK_FRAGMENT_SHADER)?;
        let u_mvp_loc = gl.get_uniform_location(program, "u_mvp");
        let u_stage_uv_loc = gl.get_uniform_location(program, "u_stage_uv");
        let u_crack_loc = gl.get_uniform_location(program, "u_crack");

        let texture = upload_rgba_texture_nearest(gl, &generate_crack_strip())?;

        let vertices = build_cube_vertices();
        let vao = gl.create_vertex_array()?;
        let vbo = gl.create_buffer()?;
        gl.bind_vertex_array(Some(vao));
        gl.bind_buffer(glow::ARRAY_BUFFER, Some(vbo));
        let bytes = std::slice::from_raw_parts(
            vertices.as_ptr() as *const u8,
            std::mem::size_of_val(vertices.as_slice()),
        );
        gl.buffer_data_u8_slice(glow::ARRAY_BUFFER, bytes, glow::STATIC_DRAW);
        let stride = (5 * std::mem::size_of::<f32>()) as i32;
        gl.enable_vertex_attrib_array(0);
        gl.vertex_attrib_pointer_f32(0, 3, glow::FLOAT, false, stride, 0);
        gl.enable_vertex_attrib_array(1);
        gl.vertex_attrib_pointer_f32(1, 2, glow::FLOAT, false, stride, 12);
        gl.bind_vertex_array(None);

        Ok(Self {
            program,
            u_mvp_loc,
            u_stage_uv_loc,
            u_crack_loc,
            vao,
            vbo,
            texture,
        })
    }

    /// Desenha o estágio de rachadura correspondente a `progress` sobre o bloco em `pos`.
    pub unsafe fn draw(&self, gl: &glow::Context, mvp: Mat4, pos: IVec3, progress: f32) {
        let stage = crack_stage(progress);
        let stage_width = 1.0 / BREAK_STAGES as f32;
        let model_mvp = mvp * Mat4::from_translation(pos.as_vec3());

        gl.use_program(Some(self.program));
        gl.uniform_matrix_4_f32_slice(self.u_mvp_loc.as_ref(), false, &model_mvp.to_cols_array());
        gl.uniform_2_f32(
            self.u_stage_uv_loc.as_ref(),
            stage as f32 * stage_width,
            stage_width,
        );
        gl.active_texture(glow::TEXTURE0);
        gl.bind_texture(glow::TEXTURE_2D, Some(self.texture));
        gl.uniform_1_i32(self.u_crack_loc.as_ref(), 0);

        // Cubo inflado em relação ao bloco: faces traseiras ficam ocultas pelo depth test,
        // então desligar o culling é seguro e dispensa depender da ordem de enrolamento.
        gl.disable(glow::CULL_FACE);
        gl.enable(glow::BLEND);
        gl.blend_func(glow::SRC_ALPHA, glow::ONE_MINUS_SRC_ALPHA);
        gl.depth_mask(false);
        // `draw_chunks` aproxima o terreno com `polygon_offset(-1, -1)`; uma folga de apenas
        // 0.002 unidades de mundo perde o depth test para isso. O decal usa um offset maior.
        gl.enable(glow::POLYGON_OFFSET_FILL);
        gl.polygon_offset(-2.0, -2.0);

        gl.bind_vertex_array(Some(self.vao));
        gl.draw_arrays(glow::TRIANGLES, 0, VERTEX_COUNT);

        gl.disable(glow::POLYGON_OFFSET_FILL);
        gl.depth_mask(true);
        gl.disable(glow::BLEND);
        gl.enable(glow::CULL_FACE);
    }
}
