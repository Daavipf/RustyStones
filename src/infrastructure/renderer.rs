use crate::application::mesher::{ChunkMesh, Vertex};
use crate::domain::block::BlockId;
use crate::domain::chunk::ChunkCoord;
use glam::{IVec3, Mat4};
use glow::HasContext;
use std::collections::HashMap;

struct GpuMesh {
    vao: glow::VertexArray,
    vbo: glow::Buffer,
    ebo: glow::Buffer,
    index_count: i32,
}

#[repr(C)]
#[derive(Debug, Clone, Copy)]
struct HudVertex {
    pos: [f32; 2],
    color: [f32; 4],
}

pub struct GlRenderer {
    program: glow::Program,
    u_mvp_loc: Option<glow::UniformLocation>,
    meshes: HashMap<ChunkCoord, GpuMesh>,
    line_program: glow::Program,
    line_u_mvp_loc: Option<glow::UniformLocation>,
    box_vao: glow::VertexArray,
    box_vbo: glow::Buffer,
    hud_program: glow::Program,
    hud_u_ortho_loc: Option<glow::UniformLocation>,
    hud_vao: glow::VertexArray,
    hud_vbo: glow::Buffer,
}

const VERTEX_SHADER: &str = r#"#version 330 core
layout (location = 0) in vec3 a_pos;
layout (location = 1) in vec3 a_color;
layout (location = 2) in vec2 a_uv;

uniform mat4 u_mvp;
out vec3 v_color;
out vec2 v_uv;
out float v_dist;

void main() {
    vec4 world_pos = vec4(a_pos, 1.0);
    gl_Position = u_mvp * world_pos;
    v_color = a_color;
    v_uv = a_uv;
    v_dist = gl_Position.w;
}
"#;

const FRAGMENT_SHADER: &str = r#"#version 330 core
in vec3 v_color;
in vec2 v_uv;
in float v_dist;
out vec4 frag_color;

void main() {
    // Distância até a borda mais próxima da face (0.0 na borda, 0.5 no centro)
    vec2 edge_dist = min(v_uv, 1.0 - v_uv);
    float d = min(edge_dist.x, edge_dist.y);

    // Espessura adaptativa ao tamanho do pixel na tela (anti-aliasing sem shimmer)
    vec2 fw = fwidth(v_uv);
    float pixel_size = max(fw.x, fw.y);
    float border_width = max(0.02, pixel_size * 1.1);

    // Atenua a borda conforme a distância para manter o horizonte limpo
    float dist_fade = 1.0 - clamp((v_dist - 16.0) / 40.0, 0.0, 1.0);
    float border_mask = (1.0 - smoothstep(border_width * 0.5, border_width * 1.5, d)) * dist_fade;

    // Escurece sutilmente a borda em 18%
    vec3 block_color = mix(v_color, v_color * 0.82, border_mask);

    vec3 sky_color = vec3(0.53, 0.81, 0.92);
    float fog_factor = clamp((v_dist - 64.0) / 48.0, 0.0, 1.0);
    vec3 final_color = mix(block_color, sky_color, fog_factor);

    frag_color = vec4(final_color, 1.0);
}
"#;

const LINE_VERTEX_SHADER: &str = r#"#version 330 core
layout (location = 0) in vec3 a_pos;
uniform mat4 u_mvp;
void main() {
    gl_Position = u_mvp * vec4(a_pos, 1.0);
}
"#;

const LINE_FRAGMENT_SHADER: &str = r#"#version 330 core
out vec4 frag_color;
void main() {
    frag_color = vec4(0.1, 0.1, 0.1, 1.0);
}
"#;

const HUD_VERTEX_SHADER: &str = r#"#version 330 core
layout (location = 0) in vec2 a_pos;
layout (location = 1) in vec4 a_color;

uniform mat4 u_ortho;
out vec4 v_color;

void main() {
    gl_Position = u_ortho * vec4(a_pos, 0.0, 1.0);
    v_color = a_color;
}
"#;

const HUD_FRAGMENT_SHADER: &str = r#"#version 330 core
in vec4 v_color;
out vec4 frag_color;

void main() {
    frag_color = v_color;
}
"#;

impl GlRenderer {
    pub unsafe fn new(gl: &glow::Context) -> Result<Self, String> {
        let program = gl.create_program()?;

        let vs = Self::compile_shader(gl, glow::VERTEX_SHADER, VERTEX_SHADER)?;
        let fs = Self::compile_shader(gl, glow::FRAGMENT_SHADER, FRAGMENT_SHADER)?;

        gl.attach_shader(program, vs);
        gl.attach_shader(program, fs);
        gl.link_program(program);

        if !gl.get_program_link_status(program) {
            return Err(gl.get_program_info_log(program));
        }

        gl.delete_shader(vs);
        gl.delete_shader(fs);

        gl.enable(glow::DEPTH_TEST);
        gl.enable(glow::CULL_FACE);
        gl.cull_face(glow::BACK);
        gl.front_face(glow::CCW);
        gl.clear_color(0.53, 0.81, 0.92, 1.0);

        let u_mvp_loc = gl.get_uniform_location(program, "u_mvp");

        let line_program = gl.create_program()?;
        let lvs = Self::compile_shader(gl, glow::VERTEX_SHADER, LINE_VERTEX_SHADER)?;
        let lfs = Self::compile_shader(gl, glow::FRAGMENT_SHADER, LINE_FRAGMENT_SHADER)?;
        gl.attach_shader(line_program, lvs);
        gl.attach_shader(line_program, lfs);
        gl.link_program(line_program);
        gl.delete_shader(lvs);
        gl.delete_shader(lfs);
        let line_u_mvp_loc = gl.get_uniform_location(line_program, "u_mvp");

        let min = -0.002_f32;
        let max = 1.002_f32;
        #[rustfmt::skip]
        let box_vertices: [f32; 72] = [
            // Base
            min, min, min,  max, min, min,
            max, min, min,  max, min, max,
            max, min, max,  min, min, max,
            min, min, max,  min, min, min,
            // Topo
            min, max, min,  max, max, min,
            max, max, min,  max, max, max,
            max, max, max,  min, max, max,
            min, max, max,  min, max, min,
            // Pilares verticais
            min, min, min,  min, max, min,
            max, min, min,  max, max, min,
            max, min, max,  max, max, max,
            min, min, max,  min, max, max,
        ];

        let box_vao = gl.create_vertex_array()?;
        let box_vbo = gl.create_buffer()?;
        gl.bind_vertex_array(Some(box_vao));
        gl.bind_buffer(glow::ARRAY_BUFFER, Some(box_vbo));
        let box_bytes = std::slice::from_raw_parts(
            box_vertices.as_ptr() as *const u8,
            std::mem::size_of_val(&box_vertices),
        );
        gl.buffer_data_u8_slice(glow::ARRAY_BUFFER, box_bytes, glow::STATIC_DRAW);
        gl.enable_vertex_attrib_array(0);
        gl.vertex_attrib_pointer_f32(0, 3, glow::FLOAT, false, 12, 0);
        gl.bind_vertex_array(None);

        gl.bind_vertex_array(None);
        gl.line_width(1.0); // Compatível com OpenGL 3.3 Core no Windows e Linux

        let hud_program = gl.create_program()?;
        let hvs = Self::compile_shader(gl, glow::VERTEX_SHADER, HUD_VERTEX_SHADER)?;
        let hfs = Self::compile_shader(gl, glow::FRAGMENT_SHADER, HUD_FRAGMENT_SHADER)?;
        gl.attach_shader(hud_program, hvs);
        gl.attach_shader(hud_program, hfs);
        gl.link_program(hud_program);
        gl.delete_shader(hvs);
        gl.delete_shader(hfs);
        let hud_u_ortho_loc = gl.get_uniform_location(hud_program, "u_ortho");

        let hud_vao = gl.create_vertex_array()?;
        let hud_vbo = gl.create_buffer()?;
        gl.bind_vertex_array(Some(hud_vao));
        gl.bind_buffer(glow::ARRAY_BUFFER, Some(hud_vbo));

        let hud_stride = std::mem::size_of::<HudVertex>() as i32;
        gl.enable_vertex_attrib_array(0);
        gl.vertex_attrib_pointer_f32(0, 2, glow::FLOAT, false, hud_stride, 0);

        gl.enable_vertex_attrib_array(1);
        gl.vertex_attrib_pointer_f32(1, 4, glow::FLOAT, false, hud_stride, 8);
        gl.bind_vertex_array(None);

        Ok(Self {
            program,
            u_mvp_loc,
            meshes: HashMap::new(),
            line_program,
            line_u_mvp_loc,
            box_vao,
            box_vbo,
            hud_program,
            hud_u_ortho_loc,
            hud_vao,
            hud_vbo,
        })
    }

    unsafe fn compile_shader(
        gl: &glow::Context,
        kind: u32,
        src: &str,
    ) -> Result<glow::Shader, String> {
        let shader = gl.create_shader(kind)?;
        gl.shader_source(shader, src);
        gl.compile_shader(shader);
        if !gl.get_shader_compile_status(shader) {
            return Err(gl.get_shader_info_log(shader));
        }
        Ok(shader)
    }

    pub unsafe fn upload_chunk_mesh(
        &mut self,
        gl: &glow::Context,
        coord: ChunkCoord,
        mesh: &ChunkMesh,
    ) {
        self.remove_chunk_mesh(gl, coord);
        if mesh.indices.is_empty() {
            return;
        }

        let vao = gl.create_vertex_array().unwrap();
        let vbo = gl.create_buffer().unwrap();
        let ebo = gl.create_buffer().unwrap();

        gl.bind_vertex_array(Some(vao));

        gl.bind_buffer(glow::ARRAY_BUFFER, Some(vbo));
        let vertex_bytes = std::slice::from_raw_parts(
            mesh.vertices.as_ptr() as *const u8,
            mesh.vertices.len() * std::mem::size_of::<Vertex>(),
        );
        gl.buffer_data_u8_slice(glow::ARRAY_BUFFER, vertex_bytes, glow::STATIC_DRAW);

        gl.bind_buffer(glow::ELEMENT_ARRAY_BUFFER, Some(ebo));
        let index_bytes = std::slice::from_raw_parts(
            mesh.indices.as_ptr() as *const u8,
            mesh.indices.len() * std::mem::size_of::<u32>(),
        );
        gl.buffer_data_u8_slice(glow::ELEMENT_ARRAY_BUFFER, index_bytes, glow::STATIC_DRAW);

        let stride = std::mem::size_of::<Vertex>() as i32;
        gl.enable_vertex_attrib_array(0);
        gl.vertex_attrib_pointer_f32(0, 3, glow::FLOAT, false, stride, 0);

        gl.enable_vertex_attrib_array(1);
        gl.vertex_attrib_pointer_f32(1, 3, glow::FLOAT, false, stride, 12);

        gl.enable_vertex_attrib_array(2);
        gl.vertex_attrib_pointer_f32(2, 2, glow::FLOAT, false, stride, 24);

        gl.bind_vertex_array(None);

        self.meshes.insert(
            coord,
            GpuMesh {
                vao,
                vbo,
                ebo,
                index_count: mesh.indices.len() as i32,
            },
        );
    }

    pub unsafe fn remove_chunk_mesh(&mut self, gl: &glow::Context, coord: ChunkCoord) {
        if let Some(gpu) = self.meshes.remove(&coord) {
            gl.delete_vertex_array(gpu.vao);
            gl.delete_buffer(gpu.vbo);
            gl.delete_buffer(gpu.ebo);
        }
    }

    pub unsafe fn render(
        &self,
        gl: &glow::Context,
        mvp: Mat4,
        selected_block: Option<IVec3>,
        viewport_size: (f32, f32),
        hotbar: &[BlockId],
        selected_slot: usize,
    ) {
        gl.clear(glow::COLOR_BUFFER_BIT | glow::DEPTH_BUFFER_BIT);
        gl.use_program(Some(self.program));
        gl.uniform_matrix_4_f32_slice(self.u_mvp_loc.as_ref(), false, &mvp.to_cols_array());

        for gpu in self.meshes.values() {
            gl.bind_vertex_array(Some(gpu.vao));
            gl.draw_elements(glow::TRIANGLES, gpu.index_count, glow::UNSIGNED_INT, 0);
        }

        if let Some(pos) = selected_block {
            let model = Mat4::from_translation(pos.as_vec3());
            let box_mvp = mvp * model;
            gl.use_program(Some(self.line_program));
            gl.uniform_matrix_4_f32_slice(
                self.line_u_mvp_loc.as_ref(),
                false,
                &box_mvp.to_cols_array(),
            );
            gl.bind_vertex_array(Some(self.box_vao));
            gl.draw_arrays(glow::LINES, 0, 24);
        }

        self.render_hud(gl, viewport_size.0, viewport_size.1, hotbar, selected_slot);
        gl.bind_vertex_array(None);
    }

    unsafe fn render_hud(
        &self,
        gl: &glow::Context,
        width: f32,
        height: f32,
        hotbar: &[BlockId],
        selected_slot: usize,
    ) {
        let mut verts: Vec<HudVertex> = Vec::with_capacity(256);

        let push_rect =
            |verts: &mut Vec<HudVertex>, x: f32, y: f32, w: f32, h: f32, color: [f32; 4]| {
                let tl = HudVertex { pos: [x, y], color };
                let tr = HudVertex {
                    pos: [x + w, y],
                    color,
                };
                let br = HudVertex {
                    pos: [x + w, y + h],
                    color,
                };
                let bl = HudVertex {
                    pos: [x, y + h],
                    color,
                };
                verts.extend_from_slice(&[tl, bl, br, br, tr, tl]);
            };

        // 1. Mira (Crosshair) centralizada em coordenadas de pixel
        let cx = (width * 0.5).floor();
        let cy = (height * 0.5).floor();
        let cross_len = 9.0;
        let cross_thick = 2.0;
        let cross_color = [0.95, 0.95, 0.95, 0.85];

        push_rect(
            &mut verts,
            cx - cross_len,
            cy - cross_thick * 0.5,
            cross_len * 2.0,
            cross_thick,
            cross_color,
        );
        push_rect(
            &mut verts,
            cx - cross_thick * 0.5,
            cy - cross_len,
            cross_thick,
            cross_len * 2.0,
            cross_color,
        );

        // 2. Hotbar na parte inferior da tela
        let slot_size = 48.0;
        let slot_gap = 6.0;
        let padding = 6.0;
        let num_slots = hotbar.len() as f32;
        let bar_w = num_slots * slot_size + (num_slots - 1.0).max(0.0) * slot_gap + padding * 2.0;
        let bar_h = slot_size + padding * 2.0;
        let bar_x = ((width - bar_w) * 0.5).floor();
        let bar_y = (height - bar_h - 18.0).floor();

        // Fundo da hotbar
        push_rect(
            &mut verts,
            bar_x,
            bar_y,
            bar_w,
            bar_h,
            [0.08, 0.08, 0.1, 0.72],
        );

        for (i, &block) in hotbar.iter().enumerate() {
            let sx = bar_x + padding + i as f32 * (slot_size + slot_gap);
            let sy = bar_y + padding;

            // Destaque branco ao redor do slot ativo
            if i == selected_slot {
                push_rect(
                    &mut verts,
                    sx - 3.0,
                    sy - 3.0,
                    slot_size + 6.0,
                    slot_size + 6.0,
                    [1.0, 1.0, 1.0, 0.95],
                );
            }

            // Fundo interno do slot
            push_rect(
                &mut verts,
                sx,
                sy,
                slot_size,
                slot_size,
                [0.18, 0.18, 0.22, 0.85],
            );

            // Ícone do bloco (com topo iluminado estilo voxel)
            if block != BlockId::Air {
                let c = block.color();
                let icon_pad = 10.0;
                let ix = sx + icon_pad;
                let iy = sy + icon_pad;
                let iw = slot_size - icon_pad * 2.0;
                let ih = slot_size - icon_pad * 2.0;

                // Corpo frontal do bloco
                push_rect(
                    &mut verts,
                    ix,
                    iy,
                    iw,
                    ih,
                    [c[0] * 0.85, c[1] * 0.85, c[2] * 0.85, 1.0],
                );
                // Faixa superior mais clara para dar volume 2.5D
                push_rect(&mut verts, ix, iy, iw, ih * 0.28, [c[0], c[1], c[2], 1.0]);
            }
        }

        // Configura estado OpenGL 2D (desativa Depth Test e Backface Culling temporariamente)
        gl.disable(glow::DEPTH_TEST);
        gl.disable(glow::CULL_FACE);
        gl.enable(glow::BLEND);
        gl.blend_func(glow::SRC_ALPHA, glow::ONE_MINUS_SRC_ALPHA);

        let ortho = Mat4::orthographic_rh_gl(0.0, width, height, 0.0, -1.0, 1.0);
        gl.use_program(Some(self.hud_program));
        gl.uniform_matrix_4_f32_slice(self.hud_u_ortho_loc.as_ref(), false, &ortho.to_cols_array());

        gl.bind_vertex_array(Some(self.hud_vao));
        gl.bind_buffer(glow::ARRAY_BUFFER, Some(self.hud_vbo));
        let bytes = std::slice::from_raw_parts(
            verts.as_ptr() as *const u8,
            verts.len() * std::mem::size_of::<HudVertex>(),
        );
        gl.buffer_data_u8_slice(glow::ARRAY_BUFFER, bytes, glow::DYNAMIC_DRAW);
        gl.draw_arrays(glow::TRIANGLES, 0, verts.len() as i32);

        // Restaura estado 3D
        gl.disable(glow::BLEND);
        gl.enable(glow::CULL_FACE);
        gl.enable(glow::DEPTH_TEST);
    }
}
