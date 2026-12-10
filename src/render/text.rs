use std::mem::size_of;

use super::shader::ShaderProgram;

const TEXT_VERT: &str = r#"
#version 330 core
layout (location = 0) in vec2 aPos;
layout (location = 1) in vec2 aUv;
layout (location = 2) in vec4 aColor;

out vec2 vUv;
out vec4 vColor;

uniform vec2 uScreenSize;

void main() {
    vec2 ndc = vec2(
        (aPos.x / uScreenSize.x) * 2.0 - 1.0,
        1.0 - (aPos.y / uScreenSize.y) * 2.0
    );
    vUv = aUv;
    vColor = aColor;
    gl_Position = vec4(ndc, 0.0, 1.0);
}
"#;

const TEXT_FRAG: &str = r#"
#version 330 core
in vec2 vUv;
in vec4 vColor;

out vec4 FragColor;

uniform sampler2D uFontAtlas;

void main() {
    float mask = texture(uFontAtlas, vUv).r;
    if (mask * vColor.a < 0.05) {
        discard;
    }
    FragColor = vec4(vColor.rgb, mask * vColor.a);
}
"#;

const GLYPH_W: usize = 8;
const GLYPH_H: usize = 8;
const ATLAS_COLS: usize = 16;
const ATLAS_ROWS: usize = 6; // ASCII 32..=127 (96 caracteres)
const TEX_W: usize = ATLAS_COLS * GLYPH_W; // 128
const TEX_H: usize = ATLAS_ROWS * GLYPH_H; // 48
const MAX_QUADS: usize = 2048;

#[repr(C)]
#[derive(Copy, Clone)]
struct UiVertex {
    pos: [f32; 2],
    uv: [f32; 2],
    color: [f32; 4],
}

pub struct BitmapTextRenderer {
    shader: ShaderProgram,
    texture_id: u32,
    vao: u32,
    vbo: u32,
    ebo: u32,
}

impl BitmapTextRenderer {
    pub fn new() -> Self {
        let shader = ShaderProgram::new(TEXT_VERT, TEXT_FRAG);
        let mut pixels = vec![0u8; TEX_W * TEX_H];

        // Tile 0 (ASCII 32 = ' ') preenchido como sólido branco para desenhar fundos retangulares
        for y in 0..GLYPH_H {
            for x in 0..GLYPH_W {
                pixels[y * TEX_W + x] = 255;
            }
        }

        // Rasteriza glifos ASCII 33..=126 no atlas 128x48
        for code in 33u8..=126u8 {
            let idx = (code - 32) as usize;
            let col = idx % ATLAS_COLS;
            let row = idx / ATLAS_COLS;
            let rows_bits = glyph_bitmap(code);

            for (gy, &bits) in rows_bits.iter().enumerate() {
                for gx in 0..GLYPH_W {
                    if (bits & (0x80 >> gx)) != 0 {
                        let px = col * GLYPH_W + gx;
                        let py = row * GLYPH_H + gy;
                        pixels[py * TEX_W + px] = 255;
                    }
                }
            }
        }

        let mut texture_id = 0;
        unsafe {
            gl::GenTextures(1, &mut texture_id);
            gl::BindTexture(gl::TEXTURE_2D, texture_id);
            gl::PixelStorei(gl::UNPACK_ALIGNMENT, 1);
            gl::TexImage2D(
                gl::TEXTURE_2D,
                0,
                gl::R8 as i32,
                TEX_W as i32,
                TEX_H as i32,
                0,
                gl::RED,
                gl::UNSIGNED_BYTE,
                pixels.as_ptr() as *const _,
            );
            gl::TexParameteri(gl::TEXTURE_2D, gl::TEXTURE_MIN_FILTER, gl::NEAREST as i32);
            gl::TexParameteri(gl::TEXTURE_2D, gl::TEXTURE_MAG_FILTER, gl::NEAREST as i32);
            gl::TexParameteri(gl::TEXTURE_2D, gl::TEXTURE_WRAP_S, gl::CLAMP_TO_EDGE as i32);
            gl::TexParameteri(gl::TEXTURE_2D, gl::TEXTURE_WRAP_T, gl::CLAMP_TO_EDGE as i32);
            gl::BindTexture(gl::TEXTURE_2D, 0);
        }

        let mut indices = Vec::with_capacity(MAX_QUADS * 6);
        for q in 0..MAX_QUADS as u32 {
            let base = q * 4;
            indices.extend_from_slice(&[base, base + 1, base + 2, base + 2, base + 3, base]);
        }

        let mut vao = 0;
        let mut vbo = 0;
        let mut ebo = 0;
        unsafe {
            gl::GenVertexArrays(1, &mut vao);
            gl::GenBuffers(1, &mut vbo);
            gl::GenBuffers(1, &mut ebo);

            gl::BindVertexArray(vao);
            gl::BindBuffer(gl::ARRAY_BUFFER, vbo);
            gl::BufferData(
                gl::ARRAY_BUFFER,
                (MAX_QUADS * 4 * size_of::<UiVertex>()) as isize,
                std::ptr::null(),
                gl::DYNAMIC_DRAW,
            );

            gl::BindBuffer(gl::ELEMENT_ARRAY_BUFFER, ebo);
            gl::BufferData(
                gl::ELEMENT_ARRAY_BUFFER,
                (indices.len() * size_of::<u32>()) as isize,
                indices.as_ptr() as *const _,
                gl::STATIC_DRAW,
            );

            let stride = size_of::<UiVertex>() as i32;
            gl::EnableVertexAttribArray(0);
            gl::VertexAttribPointer(0, 2, gl::FLOAT, gl::FALSE, stride, std::ptr::null());

            gl::EnableVertexAttribArray(1);
            gl::VertexAttribPointer(
                1,
                2,
                gl::FLOAT,
                gl::FALSE,
                stride,
                (2 * size_of::<f32>()) as *const _,
            );

            gl::EnableVertexAttribArray(2);
            gl::VertexAttribPointer(
                2,
                4,
                gl::FLOAT,
                gl::FALSE,
                stride,
                (4 * size_of::<f32>()) as *const _,
            );

            gl::BindVertexArray(0);
        }

        Self {
            shader,
            texture_id,
            vao,
            vbo,
            ebo,
        }
    }

    pub fn draw_lines(
        &self,
        screen_w: f32,
        screen_h: f32,
        start_x: f32,
        start_y: f32,
        scale: f32,
        lines: &[String],
    ) {
        if lines.is_empty() {
            return;
        }

        let char_w = GLYPH_W as f32 * scale;
        let char_h = GLYPH_H as f32 * scale;
        let line_step = char_h + 4.0 * scale;
        let pad_x = 4.0 * scale;
        let pad_y = 2.0 * scale;

        let mut verts = Vec::with_capacity(MAX_QUADS * 4);
        let solid_uv = [0.25 / TEX_W as f32, 0.25 / TEX_H as f32];
        let bg_color = [0.05, 0.06, 0.08, 0.62];
        let shadow_color = [0.08, 0.08, 0.08, 0.90];
        let fg_color = [0.95, 0.96, 0.98, 1.0];

        for (row_idx, line) in lines.iter().enumerate() {
            if line.is_empty() {
                continue;
            }
            let y = start_y + row_idx as f32 * line_step;
            let text_w = line.chars().count() as f32 * char_w;

            // Fundo retangular por linha (estilo F3)
            Self::push_quad(
                &mut verts,
                start_x - pad_x,
                y - pad_y,
                start_x + text_w + pad_x,
                y + char_h + pad_y,
                [solid_uv; 4],
                bg_color,
            );

            for (col_idx, ch) in line.chars().enumerate() {
                if ch == ' ' {
                    continue;
                }
                let code = if ch.is_ascii() && (ch as u8) >= 33 && (ch as u8) <= 126 {
                    ch as u8
                } else {
                    b'?'
                };
                let x = start_x + col_idx as f32 * char_w;
                let uvs = Self::glyph_uvs(code);

                // Sombra projetada
                Self::push_quad(
                    &mut verts,
                    x + scale,
                    y + scale,
                    x + char_w + scale,
                    y + char_h + scale,
                    uvs,
                    shadow_color,
                );
                // Glifo principal
                Self::push_quad(&mut verts, x, y, x + char_w, y + char_h, uvs, fg_color);
            }
        }

        let quad_count = (verts.len() / 4).min(MAX_QUADS);
        if quad_count == 0 {
            return;
        }

        self.shader.bind();
        self.shader.set_int("uFontAtlas", 0);
        unsafe {
            let c_name = std::ffi::CString::new("uScreenSize").unwrap();
            let loc = gl::GetUniformLocation(self.shader.id, c_name.as_ptr());
            gl::Uniform2f(loc, screen_w, screen_h);

            gl::Disable(gl::DEPTH_TEST);
            gl::Disable(gl::CULL_FACE);

            gl::ActiveTexture(gl::TEXTURE0);
            gl::BindTexture(gl::TEXTURE_2D, self.texture_id);

            gl::BindVertexArray(self.vao);
            gl::BindBuffer(gl::ARRAY_BUFFER, self.vbo);
            gl::BufferSubData(
                gl::ARRAY_BUFFER,
                0,
                (quad_count * 4 * size_of::<UiVertex>()) as isize,
                verts.as_ptr() as *const _,
            );
            gl::DrawElements(
                gl::TRIANGLES,
                (quad_count * 6) as i32,
                gl::UNSIGNED_INT,
                std::ptr::null(),
            );
            gl::BindVertexArray(0);

            gl::Enable(gl::CULL_FACE);
            gl::Enable(gl::DEPTH_TEST);
        }
    }

    #[inline]
    fn glyph_uvs(code: u8) -> [[f32; 2]; 4] {
        let idx = (code - 32) as usize;
        let col = (idx % ATLAS_COLS) as f32;
        let row = (idx / ATLAS_COLS) as f32;
        let u0 = (col * GLYPH_W as f32) / TEX_W as f32;
        let u1 = ((col + 1.0) * GLYPH_W as f32) / TEX_W as f32;
        let v0 = (row * GLYPH_H as f32) / TEX_H as f32;
        let v1 = ((row + 1.0) * GLYPH_H as f32) / TEX_H as f32;
        [[u0, v0], [u1, v0], [u1, v1], [u0, v1]]
    }

    #[inline]
    fn push_quad(
        verts: &mut Vec<UiVertex>,
        x0: f32,
        y0: f32,
        x1: f32,
        y1: f32,
        uvs: [[f32; 2]; 4],
        color: [f32; 4],
    ) {
        if verts.len() + 4 > MAX_QUADS * 4 {
            return;
        }
        verts.push(UiVertex {
            pos: [x0, y0],
            uv: uvs[0],
            color,
        });
        verts.push(UiVertex {
            pos: [x1, y0],
            uv: uvs[1],
            color,
        });
        verts.push(UiVertex {
            pos: [x1, y1],
            uv: uvs[2],
            color,
        });
        verts.push(UiVertex {
            pos: [x0, y1],
            uv: uvs[3],
            color,
        });
    }
}

impl Drop for BitmapTextRenderer {
    fn drop(&mut self) {
        unsafe {
            gl::DeleteTextures(1, &self.texture_id);
            gl::DeleteBuffers(1, &self.ebo);
            gl::DeleteBuffers(1, &self.vbo);
            gl::DeleteVertexArrays(1, &self.vao);
        }
    }
}

/// Fonte bitmap 8x8 ASCII (33..=126) embutida sem dependências externas.
fn glyph_bitmap(code: u8) -> [u8; 8] {
    let upper = match code {
        b'a'..=b'z' => code - 32,
        _ => code,
    };
    match upper {
        b'!' => [0x18, 0x18, 0x18, 0x18, 0x18, 0x00, 0x18, 0x00],
        b'"' => [0x66, 0x66, 0x24, 0x00, 0x00, 0x00, 0x00, 0x00],
        b'#' => [0x24, 0x7E, 0x24, 0x24, 0x7E, 0x24, 0x00, 0x00],
        b'%' => [0x62, 0x64, 0x08, 0x10, 0x26, 0x46, 0x00, 0x00],
        b'(' => [0x0C, 0x18, 0x30, 0x30, 0x30, 0x18, 0x0C, 0x00],
        b')' => [0x30, 0x18, 0x0C, 0x0C, 0x0C, 0x18, 0x30, 0x00],
        b'*' => [0x00, 0x24, 0x18, 0x7E, 0x18, 0x24, 0x00, 0x00],
        b'+' => [0x00, 0x18, 0x18, 0x7E, 0x18, 0x18, 0x00, 0x00],
        b',' => [0x00, 0x00, 0x00, 0x00, 0x00, 0x18, 0x18, 0x30],
        b'-' => [0x00, 0x00, 0x00, 0x7E, 0x00, 0x00, 0x00, 0x00],
        b'.' => [0x00, 0x00, 0x00, 0x00, 0x00, 0x18, 0x18, 0x00],
        b'/' => [0x02, 0x04, 0x08, 0x10, 0x20, 0x40, 0x00, 0x00],
        b'0' => [0x3C, 0x66, 0x6E, 0x76, 0x66, 0x66, 0x3C, 0x00],
        b'1' => [0x18, 0x38, 0x18, 0x18, 0x18, 0x18, 0x7E, 0x00],
        b'2' => [0x3C, 0x66, 0x06, 0x1C, 0x30, 0x66, 0x7E, 0x00],
        b'3' => [0x3C, 0x66, 0x06, 0x1C, 0x06, 0x66, 0x3C, 0x00],
        b'4' => [0x0E, 0x1E, 0x36, 0x66, 0x7F, 0x06, 0x0F, 0x00],
        b'5' => [0x7E, 0x60, 0x7C, 0x06, 0x06, 0x66, 0x3C, 0x00],
        b'6' => [0x1C, 0x30, 0x60, 0x7C, 0x66, 0x66, 0x3C, 0x00],
        b'7' => [0x7E, 0x66, 0x06, 0x0C, 0x18, 0x18, 0x18, 0x00],
        b'8' => [0x3C, 0x66, 0x66, 0x3C, 0x66, 0x66, 0x3C, 0x00],
        b'9' => [0x3C, 0x66, 0x66, 0x3E, 0x06, 0x0C, 0x38, 0x00],
        b':' => [0x00, 0x18, 0x18, 0x00, 0x00, 0x18, 0x18, 0x00],
        b';' => [0x00, 0x18, 0x18, 0x00, 0x00, 0x18, 0x18, 0x30],
        b'<' => [0x06, 0x0C, 0x18, 0x30, 0x18, 0x0C, 0x06, 0x00],
        b'=' => [0x00, 0x00, 0x7E, 0x00, 0x7E, 0x00, 0x00, 0x00],
        b'>' => [0x60, 0x30, 0x18, 0x0C, 0x18, 0x30, 0x60, 0x00],
        b'?' => [0x3C, 0x66, 0x06, 0x0C, 0x18, 0x00, 0x18, 0x00],
        b'A' => [0x18, 0x3C, 0x66, 0x66, 0x7E, 0x66, 0x66, 0x00],
        b'B' => [0x7C, 0x66, 0x66, 0x7C, 0x66, 0x66, 0x7C, 0x00],
        b'C' => [0x3C, 0x66, 0x60, 0x60, 0x60, 0x66, 0x3C, 0x00],
        b'D' => [0x78, 0x6C, 0x66, 0x66, 0x66, 0x6C, 0x78, 0x00],
        b'E' => [0x7E, 0x60, 0x60, 0x7C, 0x60, 0x60, 0x7E, 0x00],
        b'F' => [0x7E, 0x60, 0x60, 0x7C, 0x60, 0x60, 0x60, 0x00],
        b'G' => [0x3C, 0x66, 0x60, 0x6E, 0x66, 0x66, 0x3E, 0x00],
        b'H' => [0x66, 0x66, 0x66, 0x7E, 0x66, 0x66, 0x66, 0x00],
        b'I' => [0x3C, 0x18, 0x18, 0x18, 0x18, 0x18, 0x3C, 0x00],
        b'J' => [0x1E, 0x0C, 0x0C, 0x0C, 0x6C, 0x6C, 0x38, 0x00],
        b'K' => [0x66, 0x6C, 0x78, 0x70, 0x78, 0x6C, 0x66, 0x00],
        b'L' => [0x60, 0x60, 0x60, 0x60, 0x60, 0x60, 0x7E, 0x00],
        b'M' => [0x63, 0x77, 0x7F, 0x6B, 0x63, 0x63, 0x63, 0x00],
        b'N' => [0x66, 0x76, 0x7E, 0x7E, 0x6E, 0x66, 0x66, 0x00],
        b'O' => [0x3C, 0x66, 0x66, 0x66, 0x66, 0x66, 0x3C, 0x00],
        b'P' => [0x7C, 0x66, 0x66, 0x7C, 0x60, 0x60, 0x60, 0x00],
        b'Q' => [0x3C, 0x66, 0x66, 0x66, 0x6A, 0x6C, 0x36, 0x00],
        b'R' => [0x7C, 0x66, 0x66, 0x7C, 0x6C, 0x66, 0x66, 0x00],
        b'S' => [0x3C, 0x66, 0x60, 0x3C, 0x06, 0x66, 0x3C, 0x00],
        b'T' => [0x7E, 0x18, 0x18, 0x18, 0x18, 0x18, 0x18, 0x00],
        b'U' => [0x66, 0x66, 0x66, 0x66, 0x66, 0x66, 0x3C, 0x00],
        b'V' => [0x66, 0x66, 0x66, 0x66, 0x66, 0x3C, 0x18, 0x00],
        b'W' => [0x63, 0x63, 0x63, 0x6B, 0x7F, 0x77, 0x63, 0x00],
        b'X' => [0x66, 0x66, 0x3C, 0x18, 0x3C, 0x66, 0x66, 0x00],
        b'Y' => [0x66, 0x66, 0x66, 0x3C, 0x18, 0x18, 0x18, 0x00],
        b'Z' => [0x7E, 0x06, 0x0C, 0x18, 0x30, 0x60, 0x7E, 0x00],
        b'[' => [0x3C, 0x30, 0x30, 0x30, 0x30, 0x30, 0x3C, 0x00],
        b'\\' => [0x40, 0x20, 0x10, 0x08, 0x04, 0x02, 0x00, 0x00],
        b']' => [0x3C, 0x0C, 0x0C, 0x0C, 0x0C, 0x0C, 0x3C, 0x00],
        b'_' => [0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x7E, 0x00],
        b'|' => [0x18, 0x18, 0x18, 0x18, 0x18, 0x18, 0x18, 0x00],
        _ => [0x3C, 0x66, 0x06, 0x0C, 0x18, 0x00, 0x18, 0x00],
    }
}
