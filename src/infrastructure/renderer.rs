use std::collections::HashMap;
use std::path::Path;

use glam::{IVec3, Mat4, Quat, Vec3};
use glow::HasContext;

use crate::application::mesher::{ChunkMesh, Vertex};
use crate::domain::block::BlockId;
use crate::domain::chunk::ChunkCoord;
use crate::domain::entity::{Entity, MobKind};
use crate::domain::inventory::{FoodType, Inventory, ItemStack};
use crate::domain::item_drop::DroppedItem;
use crate::domain::texture_atlas::{BlockFace, TextureUvProvider};
use crate::infrastructure::texture_loader::{
    load_bitmap_font, AtlasBuilder, TextureAtlas, UiAtlas,
};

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
    uv: [f32; 2],
    color: [f32; 4],
    tex_mode: f32, // 0.0 = cor sólida, 1.0 = atlas de blocos, 2.0 = fonte bitmap
}

pub struct InventoryLayout {
    pub panel_x: f32,
    pub panel_y: f32,
    pub panel_w: f32,
    pub panel_h: f32,
    pub slot_size: f32,
    pub slot_rects: [(f32, f32, f32, f32); 36], // (x, y, w, h) para slots 0..36
}

impl InventoryLayout {
    pub fn compute(width: f32, height: f32) -> Self {
        let cols = 9usize;
        let slot_size = 46.0;
        let gap = 6.0;
        let pad = 16.0;
        let section_gap = 16.0;

        let panel_w = cols as f32 * slot_size + (cols - 1) as f32 * gap + pad * 2.0;
        let panel_h = 34.0 + 4.0 * slot_size + 3.0 * gap + section_gap + pad;
        let panel_x = ((width - panel_w) * 0.5).floor();
        let panel_y = ((height - panel_h) * 0.5).floor();

        let mut slot_rects = [(0.0, 0.0, 0.0, 0.0); 36];

        // Slots 9..36: Grade interna 3x9 (de cima para baixo)
        let grid_start_y = panel_y + 34.0;
        for row in 0..3 {
            for col in 0..cols {
                let idx = 9 + row * cols + col;
                let sx = panel_x + pad + col as f32 * (slot_size + gap);
                let sy = grid_start_y + row as f32 * (slot_size + gap);
                slot_rects[idx] = (sx, sy, slot_size, slot_size);
            }
        }

        // Slots 0..9: Hotbar na base do painel do inventário
        let hotbar_y = grid_start_y + 3.0 * (slot_size + gap) + section_gap - gap;
        for col in 0..cols {
            let sx = panel_x + pad + col as f32 * (slot_size + gap);
            slot_rects[col] = (sx, hotbar_y, slot_size, slot_size);
        }

        Self {
            panel_x,
            panel_y,
            panel_w,
            panel_h,
            slot_size,
            slot_rects,
        }
    }

    pub fn slot_at(&self, mx: f32, my: f32) -> Option<usize> {
        for (i, &(x, y, w, h)) in self.slot_rects.iter().enumerate() {
            if mx >= x && mx <= x + w && my >= y && my <= y + h {
                return Some(i);
            }
        }
        None
    }
}

pub struct GlRenderer {
    program: glow::Program,
    u_mvp_loc: Option<glow::UniformLocation>,
    u_atlas_loc: Option<glow::UniformLocation>,
    meshes: HashMap<ChunkCoord, GpuMesh>,
    pub atlas: TextureAtlas,
    font_texture: glow::Texture,
    drop_vao: glow::VertexArray,
    drop_vbo: glow::Buffer,
    line_program: glow::Program,
    line_u_mvp_loc: Option<glow::UniformLocation>,
    box_vao: glow::VertexArray,
    box_vbo: glow::Buffer,
    hud_program: glow::Program,
    hud_u_ortho_loc: Option<glow::UniformLocation>,
    hud_u_atlas_loc: Option<glow::UniformLocation>,
    hud_u_font_loc: Option<glow::UniformLocation>,
    hud_vao: glow::VertexArray,
    hud_vbo: glow::Buffer,
    pub ui_atlas: UiAtlas,
    hud_u_ui_loc: Option<glow::UniformLocation>,
}

const VERTEX_SHADER: &str = r#"#version 330 core
layout (location = 0) in vec3 a_pos;
layout (location = 1) in float a_shade;
layout (location = 2) in vec2 a_atlas_uv;
layout (location = 3) in vec2 a_local_uv;
layout (location = 4) in float a_hurt_flash;

uniform mat4 u_mvp;

out float v_shade;
out vec2 v_atlas_uv;
out vec2 v_local_uv;
out float v_dist;
out float v_hurt_flash;

void main() {
    vec4 world_pos = vec4(a_pos, 1.0);
    gl_Position = u_mvp * world_pos;
    v_shade = a_shade;
    v_atlas_uv = a_atlas_uv;
    v_local_uv = a_local_uv;
    v_dist = gl_Position.w;
    v_hurt_flash = a_hurt_flash;
}
"#;

const FRAGMENT_SHADER: &str = r#"#version 330 core
in float v_shade;
in vec2 v_atlas_uv;
in vec2 v_local_uv;
in float v_dist;
in float v_hurt_flash;

uniform sampler2D u_atlas;

out vec4 frag_color;

void main() {
    vec3 tex_color = texture(u_atlas, v_atlas_uv).rgb * v_shade;

    vec2 edge_dist = min(v_local_uv, 1.0 - v_local_uv);
    float d = min(edge_dist.x, edge_dist.y);
    vec2 fw = fwidth(v_local_uv);
    float pixel_size = max(fw.x, fw.y);
    float border_width = max(0.015, pixel_size * 1.0);
    float dist_fade = 1.0 - clamp((v_dist - 16.0) / 40.0, 0.0, 1.0);
    float border_mask = (1.0 - smoothstep(border_width * 0.5, border_width * 1.5, d)) * dist_fade;

    vec3 block_color = mix(tex_color, tex_color * 0.88, border_mask);

    // Pisca o mob em vermelho durante os 0.5s de invulnerabilidade
    block_color = mix(block_color, vec3(0.95, 0.12, 0.12), clamp(v_hurt_flash, 0.0, 0.72));

    vec3 sky_color = vec3(0.53, 0.81, 0.92);
    float fog_factor = clamp((v_dist - 64.0) / 48.0, 0.0, 1.0);
    frag_color = vec4(mix(block_color, sky_color, fog_factor), 1.0);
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
layout (location = 1) in vec2 a_uv;
layout (location = 2) in vec4 a_color;
layout (location = 3) in float a_tex_mode;

uniform mat4 u_ortho;

out vec2 v_uv;
out vec4 v_color;
out float v_tex_mode;

void main() {
    gl_Position = u_ortho * vec4(a_pos, 0.0, 1.0);
    v_uv = a_uv;
    v_color = a_color;
    v_tex_mode = a_tex_mode;
}
"#;

const HUD_FRAGMENT_SHADER: &str = r#"#version 330 core
in vec2 v_uv;
in vec4 v_color;
in float v_tex_mode;

uniform sampler2D u_atlas;
uniform sampler2D u_font;
uniform sampler2D u_ui;

out vec4 frag_color;

void main() {
    if (v_tex_mode > 2.5) {
        frag_color = texture(u_ui, v_uv) * v_color;
    } else if (v_tex_mode > 1.5) {
        vec4 glyph = texture(u_font, v_uv);
        frag_color = vec4(v_color.rgb, v_color.a * glyph.a);
    } else if (v_tex_mode > 0.5) {
        frag_color = texture(u_atlas, v_uv) * v_color;
    } else {
        frag_color = v_color;
    }
}
"#;

impl GlRenderer {
    pub unsafe fn new(gl: &glow::Context) -> Result<Self, String> {
        // 1. Constrói Texture Atlas a partir de assets/textures/blocks/*.png
        let blocks_dir = Path::new("assets/textures/blocks");
        let mut builder = AtlasBuilder::new();
        builder.register_tile("grass_top", blocks_dir);
        builder.register_tile("grass_side", blocks_dir);
        builder.register_tile("dirt", blocks_dir);
        builder.register_tile("stone", blocks_dir);
        builder.register_tile("sand", blocks_dir);
        builder.register_tile("wood_side", blocks_dir);
        builder.register_tile("wood_top", blocks_dir);
        builder.register_tile("leaves", blocks_dir);
        builder.register_tile("cactus_side", blocks_dir);
        builder.register_tile("cactus_top", blocks_dir);
        builder.register_tile("bedrock", blocks_dir);

        builder.map_all_faces(BlockId::Grass, "grass_side");
        builder.map_face(BlockId::Grass, BlockFace::Top, "grass_top");
        builder.map_face(BlockId::Grass, BlockFace::Bottom, "dirt");
        builder.map_all_faces(BlockId::Dirt, "dirt");
        builder.map_all_faces(BlockId::Stone, "stone");
        builder.map_all_faces(BlockId::Sand, "sand");
        builder.map_all_faces(BlockId::Wood, "wood_side");
        builder.map_face(BlockId::Wood, BlockFace::Top, "wood_top");
        builder.map_face(BlockId::Wood, BlockFace::Bottom, "wood_top");
        builder.map_all_faces(BlockId::Leaves, "leaves");
        builder.map_all_faces(BlockId::Cactus, "cactus_side");
        builder.map_face(BlockId::Cactus, BlockFace::Top, "cactus_top");
        builder.map_face(BlockId::Cactus, BlockFace::Bottom, "cactus_top");
        builder.map_all_faces(BlockId::Bedrock, "bedrock");

        let atlas = builder.build(gl)?;
        let font_texture = load_bitmap_font(gl, Path::new("assets/textures/font.png"))?;
        let ui_atlas = UiAtlas::load(gl, Path::new("assets/textures/ui"))?;

        // 2. Pipeline 3D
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
        let u_atlas_loc = gl.get_uniform_location(program, "u_atlas");

        // VAO/VBO dinâmico para itens dropados no mundo (reutiliza o layout de Vertex)
        let drop_vao = gl.create_vertex_array()?;
        let drop_vbo = gl.create_buffer()?;
        gl.bind_vertex_array(Some(drop_vao));
        gl.bind_buffer(glow::ARRAY_BUFFER, Some(drop_vbo));
        let stride = std::mem::size_of::<Vertex>() as i32;
        gl.enable_vertex_attrib_array(0);
        gl.vertex_attrib_pointer_f32(0, 3, glow::FLOAT, false, stride, 0);
        gl.enable_vertex_attrib_array(1);
        gl.vertex_attrib_pointer_f32(1, 1, glow::FLOAT, false, stride, 12);
        gl.enable_vertex_attrib_array(2);
        gl.vertex_attrib_pointer_f32(2, 2, glow::FLOAT, false, stride, 16);
        gl.enable_vertex_attrib_array(3);
        gl.vertex_attrib_pointer_f32(3, 2, glow::FLOAT, false, stride, 24);
        gl.enable_vertex_attrib_array(4);
        gl.vertex_attrib_pointer_f32(4, 1, glow::FLOAT, false, stride, 32);
        gl.bind_vertex_array(None);

        // 3. Pipeline Wireframe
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
            min, min, min,  max, min, min,   max, min, min,  max, min, max,
            max, min, max,  min, min, max,   min, min, max,  min, min, min,
            min, max, min,  max, max, min,   max, max, min,  max, max, max,
            max, max, max,  min, max, max,   min, max, max,  min, max, min,
            min, min, min,  min, max, min,   max, min, min,  max, max, min,
            max, min, max,  max, max, max,   min, min, max,  min, max, max,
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
        gl.line_width(1.0);

        // 4. Pipeline HUD 2D (Ubershader: Cor + Atlas + Fonte Bitmap)
        let hud_program = gl.create_program()?;
        let hvs = Self::compile_shader(gl, glow::VERTEX_SHADER, HUD_VERTEX_SHADER)?;
        let hfs = Self::compile_shader(gl, glow::FRAGMENT_SHADER, HUD_FRAGMENT_SHADER)?;
        gl.attach_shader(hud_program, hvs);
        gl.attach_shader(hud_program, hfs);
        gl.link_program(hud_program);
        gl.delete_shader(hvs);
        gl.delete_shader(hfs);

        let hud_u_ortho_loc = gl.get_uniform_location(hud_program, "u_ortho");
        let hud_u_atlas_loc = gl.get_uniform_location(hud_program, "u_atlas");
        let hud_u_font_loc = gl.get_uniform_location(hud_program, "u_font");
        let hud_u_ui_loc = gl.get_uniform_location(hud_program, "u_ui");

        let hud_vao = gl.create_vertex_array()?;
        let hud_vbo = gl.create_buffer()?;
        gl.bind_vertex_array(Some(hud_vao));
        gl.bind_buffer(glow::ARRAY_BUFFER, Some(hud_vbo));
        let hud_stride = std::mem::size_of::<HudVertex>() as i32;
        gl.enable_vertex_attrib_array(0);
        gl.vertex_attrib_pointer_f32(0, 2, glow::FLOAT, false, hud_stride, 0);
        gl.enable_vertex_attrib_array(1);
        gl.vertex_attrib_pointer_f32(1, 2, glow::FLOAT, false, hud_stride, 8);
        gl.enable_vertex_attrib_array(2);
        gl.vertex_attrib_pointer_f32(2, 4, glow::FLOAT, false, hud_stride, 16);
        gl.enable_vertex_attrib_array(3);
        gl.vertex_attrib_pointer_f32(3, 1, glow::FLOAT, false, hud_stride, 32);
        gl.bind_vertex_array(None);

        Ok(Self {
            program,
            u_mvp_loc,
            u_atlas_loc,
            meshes: HashMap::new(),
            atlas,
            font_texture,
            drop_vao,
            drop_vbo,
            line_program,
            line_u_mvp_loc,
            box_vao,
            box_vbo,
            hud_program,
            hud_u_ortho_loc,
            hud_u_atlas_loc,
            hud_u_font_loc,
            hud_vao,
            hud_vbo,
            ui_atlas,
            hud_u_ui_loc,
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
        gl.vertex_attrib_pointer_f32(1, 1, glow::FLOAT, false, stride, 12);
        gl.enable_vertex_attrib_array(2);
        gl.vertex_attrib_pointer_f32(2, 2, glow::FLOAT, false, stride, 16);
        gl.enable_vertex_attrib_array(3);
        gl.vertex_attrib_pointer_f32(3, 2, glow::FLOAT, false, stride, 24);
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
        inventory: &Inventory,
        inventory_open: bool,
        cursor_pos: (f32, f32),
        drops: &[DroppedItem],
        entities: &[Entity],
        hud_debug_text: &str,
        health: f32,
        hunger: f32,
        eat_progress: f32,
        damage_flash: f32,
    ) {
        gl.clear(glow::COLOR_BUFFER_BIT | glow::DEPTH_BUFFER_BIT);

        gl.active_texture(glow::TEXTURE0);
        gl.bind_texture(glow::TEXTURE_2D, Some(self.atlas.texture));

        gl.use_program(Some(self.program));
        gl.uniform_1_i32(self.u_atlas_loc.as_ref(), 0);
        gl.uniform_matrix_4_f32_slice(self.u_mvp_loc.as_ref(), false, &mvp.to_cols_array());

        for gpu in self.meshes.values() {
            gl.bind_vertex_array(Some(gpu.vao));
            gl.draw_elements(glow::TRIANGLES, gpu.index_count, glow::UNSIGNED_INT, 0);
        }

        self.render_drops(gl, mvp, drops);
        self.render_entities(gl, mvp, entities);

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

        self.render_hud(
            gl,
            viewport_size.0,
            viewport_size.1,
            inventory,
            inventory_open,
            cursor_pos,
            hud_debug_text,
            health,
            hunger,
            eat_progress,
            damage_flash,
        );
        gl.bind_vertex_array(None);
    }

    unsafe fn render_hud(
        &self,
        gl: &glow::Context,
        width: f32,
        height: f32,
        inventory: &Inventory,
        inventory_open: bool,
        cursor_pos: (f32, f32),
        hud_debug_text: &str,
        health: f32,
        hunger: f32,
        eat_progress: f32,
        damage_flash: f32,
    ) {
        let mut verts: Vec<HudVertex> = Vec::with_capacity(1024);

        let push_quad = |verts: &mut Vec<HudVertex>,
                         x: f32,
                         y: f32,
                         w: f32,
                         h: f32,
                         uv: [f32; 4],
                         color: [f32; 4],
                         tex_mode: f32| {
            let tl = HudVertex {
                pos: [x, y],
                uv: [uv[0], uv[1]],
                color,
                tex_mode,
            };
            let tr = HudVertex {
                pos: [x + w, y],
                uv: [uv[2], uv[1]],
                color,
                tex_mode,
            };
            let br = HudVertex {
                pos: [x + w, y + h],
                uv: [uv[2], uv[3]],
                color,
                tex_mode,
            };
            let bl = HudVertex {
                pos: [x, y + h],
                uv: [uv[0], uv[3]],
                color,
                tex_mode,
            };
            verts.extend_from_slice(&[tl, bl, br, br, tr, tl]);
        };

        let draw_text = |verts: &mut Vec<HudVertex>,
                         text: &str,
                         mut x: f32,
                         y: f32,
                         scale: f32,
                         color: [f32; 4]| {
            let advance = 8.0 * scale;
            for byte in text.bytes() {
                if (32..127).contains(&byte) {
                    let gx = (byte % 16) as f32 / 16.0;
                    let gy = (byte / 16) as f32 / 8.0;
                    let gw = 1.0 / 16.0;
                    let gh = 1.0 / 8.0;
                    push_quad(
                        verts,
                        x + scale,
                        y + scale,
                        advance,
                        advance,
                        [gx, gy, gx + gw, gy + gh],
                        [0.0, 0.0, 0.0, color[3] * 0.75],
                        2.0,
                    );
                    push_quad(
                        verts,
                        x,
                        y,
                        advance,
                        advance,
                        [gx, gy, gx + gw, gy + gh],
                        color,
                        2.0,
                    );
                }
                x += advance;
            }
        };

        // Helper para desenhar ícone + contador numérico de um ItemStack dentro de um slot
        let draw_stack_in_slot =
            |verts: &mut Vec<HudVertex>, sx: f32, sy: f32, size: f32, stack: ItemStack| {
                let pad = (size * 0.17).floor();
                let iw = size - pad * 2.0;
                if let Some(block) = stack.item.as_block() {
                    if block != BlockId::Air {
                        let uv = self.atlas.get_uv(block, BlockFace::South);
                        push_quad(
                            verts,
                            sx + pad,
                            sy + pad,
                            iw,
                            iw,
                            [uv.u_min, uv.v_min, uv.u_max, uv.v_max],
                            [1.0, 1.0, 1.0, 1.0],
                            1.0,
                        );
                    }
                } else if let Some(food) = stack.item.as_food() {
                    let tile = match food {
                        FoodType::Apple => "apple",
                        FoodType::CookedBeef => "cooked_beef",
                    };
                    let uv = self.ui_atlas.get(tile);
                    push_quad(
                        verts,
                        sx + pad,
                        sy + pad,
                        iw,
                        iw,
                        [uv.u_min, uv.v_min, uv.u_max, uv.v_max],
                        [1.0, 1.0, 1.0, 1.0],
                        3.0,
                    );
                }

                if stack.count > 1 {
                    let count_str = format!("{}", stack.count);
                    let scale = 1.6;
                    let text_w = count_str.len() as f32 * 8.0 * scale;
                    draw_text(
                        verts,
                        &count_str,
                        sx + size - text_w - 3.0,
                        sy + size - 8.0 * scale - 2.0,
                        scale,
                        [1.0, 1.0, 1.0, 1.0],
                    );
                }
            };

        // 1. Texto HUD superior esquerdo (FPS e Coordenadas)
        draw_text(
            &mut verts,
            hud_debug_text,
            14.0,
            14.0,
            2.0,
            [1.0, 1.0, 1.0, 0.95],
        );

        // 2. Mira (Crosshair) centralizada (somente quando o inventário estiver fechado)
        if !inventory_open {
            let cx = (width * 0.5).floor();
            let cy = (height * 0.5).floor();
            push_quad(
                &mut verts,
                cx - 9.0,
                cy - 1.0,
                18.0,
                2.0,
                [0.0; 4],
                [0.95, 0.95, 0.95, 0.85],
                0.0,
            );
            push_quad(
                &mut verts,
                cx - 1.0,
                cy - 9.0,
                2.0,
                18.0,
                [0.0; 4],
                [0.95, 0.95, 0.95, 0.85],
                0.0,
            );
        }

        // 3. Hotbar na parte inferior da tela (conectada aos 9 primeiros slots do Inventory)
        let hotbar = inventory.hotbar_slice();
        let slot_size = 48.0;
        let slot_gap = 6.0;
        let padding = 6.0;
        let num_slots = hotbar.len() as f32;
        let bar_w = num_slots * slot_size + (num_slots - 1.0).max(0.0) * slot_gap + padding * 2.0;
        let bar_h = slot_size + padding * 2.0;
        let bar_x = ((width - bar_w) * 0.5).floor();
        let bar_y = (height - bar_h - 18.0).floor();

        push_quad(
            &mut verts,
            bar_x,
            bar_y,
            bar_w,
            bar_h,
            [0.0; 4],
            [0.08, 0.08, 0.1, 0.72],
            0.0,
        );

        for (i, slot_opt) in hotbar.iter().enumerate() {
            let sx = bar_x + padding + i as f32 * (slot_size + slot_gap);
            let sy = bar_y + padding;

            if i == inventory.selected_hotbar {
                push_quad(
                    &mut verts,
                    sx - 3.0,
                    sy - 3.0,
                    slot_size + 6.0,
                    slot_size + 6.0,
                    [0.0; 4],
                    [1.0, 1.0, 1.0, 0.95],
                    0.0,
                );
            }

            push_quad(
                &mut verts,
                sx,
                sy,
                slot_size,
                slot_size,
                [0.0; 4],
                [0.18, 0.18, 0.22, 0.85],
                0.0,
            );

            if let Some(stack) = *slot_opt {
                draw_stack_in_slot(&mut verts, sx, sy, slot_size, stack);
            }

            let slot_num = format!("{}", i + 1);
            draw_text(
                &mut verts,
                &slot_num,
                sx + 4.0,
                sy + 3.0,
                1.4,
                [0.85, 0.85, 0.85, 0.85],
            );
        }

        // Nome do item selecionado acima da hotbar
        if !inventory_open {
            if let Some(active_stack) = inventory.selected_stack() {
                let label = active_stack.item.name();
                let label_w = label.len() as f32 * 16.0;
                draw_text(
                    &mut verts,
                    label,
                    ((width - label_w) * 0.5).floor(),
                    bar_y - 24.0,
                    2.0,
                    [1.0, 1.0, 1.0, 0.95],
                );
            }
        }

        // Barras de Vida (10 corações) e Fome (10 pernis) acima da hotbar
        let icon_sz = 18.0;
        let icon_step = 19.0;
        let bars_y = bar_y - 46.0;
        let hp_int = health.ceil() as i32;
        let hunger_int = hunger.ceil() as i32;

        // 10 Corações alinhados à esquerda da hotbar
        for i in 0..10 {
            let hx = bar_x + i as f32 * icon_step;
            let threshold = (i + 1) * 2;
            let tex_name = if hp_int >= threshold {
                "heart_full"
            } else if hp_int == threshold - 1 {
                "heart_half"
            } else {
                "heart_empty"
            };
            let uv = self.ui_atlas.get(tex_name);
            push_quad(
                &mut verts,
                hx,
                bars_y,
                icon_sz,
                icon_sz,
                [uv.u_min, uv.v_min, uv.u_max, uv.v_max],
                [1.0, 1.0, 1.0, 1.0],
                3.0,
            );
        }

        // 10 Pernis alinhados à direita da hotbar (da direita para a esquerda, como no Minecraft)
        for i in 0..10 {
            let fx = (bar_x + bar_w) - (i + 1) as f32 * icon_step;
            let threshold = (i + 1) * 2;
            let tex_name = if hunger_int >= threshold {
                "hunger_full"
            } else if hunger_int == threshold - 1 {
                "hunger_half"
            } else {
                "hunger_empty"
            };
            let uv = self.ui_atlas.get(tex_name);
            push_quad(
                &mut verts,
                fx,
                bars_y,
                icon_sz,
                icon_sz,
                [uv.u_min, uv.v_min, uv.u_max, uv.v_max],
                [1.0, 1.0, 1.0, 1.0],
                3.0,
            );
        }

        // Barra de progresso ao comer (1.2s)
        if eat_progress > 0.0 {
            let pb_w = 140.0;
            let pb_h = 8.0;
            let pb_x = ((width - pb_w) * 0.5).floor();
            let pb_y = (height * 0.5 + 24.0).floor();
            push_quad(
                &mut verts,
                pb_x,
                pb_y,
                pb_w,
                pb_h,
                [0.0; 4],
                [0.1, 0.1, 0.1, 0.8],
                0.0,
            );
            push_quad(
                &mut verts,
                pb_x + 1.0,
                pb_y + 1.0,
                (pb_w - 2.0) * eat_progress,
                pb_h - 2.0,
                [0.0; 4],
                [0.95, 0.72, 0.2, 0.95],
                0.0,
            );
        }

        // Vinheta vermelha breve ao sofrer dano
        if damage_flash > 0.0 {
            push_quad(
                &mut verts,
                0.0,
                0.0,
                width,
                height,
                [0.0; 4],
                [0.85, 0.05, 0.05, (damage_flash * 0.35).min(0.35)],
                0.0,
            );
        }

        // 4. Painel Modal do Inventário (tecla E)
        if inventory_open {
            push_quad(
                &mut verts,
                0.0,
                0.0,
                width,
                height,
                [0.0; 4],
                [0.0, 0.0, 0.0, 0.58],
                0.0,
            );

            let layout = InventoryLayout::compute(width, height);
            push_quad(
                &mut verts,
                layout.panel_x,
                layout.panel_y,
                layout.panel_w,
                layout.panel_h,
                [0.0; 4],
                [0.14, 0.14, 0.17, 0.96],
                0.0,
            );
            draw_text(
                &mut verts,
                "INVENTARIO (E PARA FECHAR)",
                layout.panel_x + 16.0,
                layout.panel_y + 10.0,
                1.6,
                [0.92, 0.92, 0.95, 1.0],
            );

            let hovered = layout.slot_at(cursor_pos.0, cursor_pos.1);

            for (idx, &(sx, sy, sw, sh)) in layout.slot_rects.iter().enumerate() {
                let is_hovered = hovered == Some(idx);
                let bg = if is_hovered {
                    [0.34, 0.34, 0.40, 0.95]
                } else {
                    [0.22, 0.22, 0.26, 0.90]
                };
                push_quad(&mut verts, sx, sy, sw, sh, [0.0; 4], bg, 0.0);

                if let Some(stack) = inventory.slots[idx] {
                    draw_stack_in_slot(&mut verts, sx, sy, sw, stack);
                }
            }

            // Tooltip com nome do item sob o cursor
            if inventory.cursor_stack.is_none() {
                if let Some(h_idx) = hovered {
                    if let Some(stack) = inventory.slots[h_idx] {
                        let name = stack.item.name();
                        draw_text(
                            &mut verts,
                            name,
                            cursor_pos.0 + 14.0,
                            cursor_pos.1 - 14.0,
                            1.8,
                            [1.0, 0.95, 0.6, 1.0],
                        );
                    }
                }
            }

            // Item preso ao ponteiro do mouse
            if let Some(cur_stack) = inventory.cursor_stack {
                let half = layout.slot_size * 0.5;
                draw_stack_in_slot(
                    &mut verts,
                    cursor_pos.0 - half,
                    cursor_pos.1 - half,
                    layout.slot_size,
                    cur_stack,
                );
            }
        }

        gl.disable(glow::DEPTH_TEST);
        gl.disable(glow::CULL_FACE);
        gl.enable(glow::BLEND);
        gl.blend_func(glow::SRC_ALPHA, glow::ONE_MINUS_SRC_ALPHA);

        gl.active_texture(glow::TEXTURE0);
        gl.bind_texture(glow::TEXTURE_2D, Some(self.atlas.texture));
        gl.active_texture(glow::TEXTURE1);
        gl.bind_texture(glow::TEXTURE_2D, Some(self.font_texture));

        let ortho = Mat4::orthographic_rh_gl(0.0, width, height, 0.0, -1.0, 1.0);
        gl.use_program(Some(self.hud_program));
        gl.uniform_matrix_4_f32_slice(self.hud_u_ortho_loc.as_ref(), false, &ortho.to_cols_array());
        gl.uniform_1_i32(self.hud_u_atlas_loc.as_ref(), 0);
        gl.uniform_1_i32(self.hud_u_font_loc.as_ref(), 1);

        gl.bind_vertex_array(Some(self.hud_vao));
        gl.bind_buffer(glow::ARRAY_BUFFER, Some(self.hud_vbo));
        let bytes = std::slice::from_raw_parts(
            verts.as_ptr() as *const u8,
            verts.len() * std::mem::size_of::<HudVertex>(),
        );
        gl.buffer_data_u8_slice(glow::ARRAY_BUFFER, bytes, glow::DYNAMIC_DRAW);
        gl.active_texture(glow::TEXTURE2);
        gl.bind_texture(glow::TEXTURE_2D, Some(self.ui_atlas.texture));
        gl.uniform_1_i32(self.hud_u_ui_loc.as_ref(), 2);
        gl.draw_arrays(glow::TRIANGLES, 0, verts.len() as i32);

        gl.active_texture(glow::TEXTURE0);
        gl.disable(glow::BLEND);
        gl.enable(glow::CULL_FACE);
        gl.enable(glow::DEPTH_TEST);
    }

    unsafe fn render_drops(&self, gl: &glow::Context, mvp: Mat4, drops: &[DroppedItem]) {
        if drops.is_empty() {
            return;
        }
        gl.use_program(Some(self.program));
        gl.bind_vertex_array(Some(self.drop_vao));

        #[rustfmt::skip]
        const UNIT_CUBE: [([f32; 3], f32, [f32; 2], usize); 36] = [
            // Top (+Y)
            ([-0.5, 0.5, 0.5], 1.0, [0.0, 1.0], 0), ([0.5, 0.5, 0.5], 1.0, [1.0, 1.0], 0), ([0.5, 0.5, -0.5], 1.0, [1.0, 0.0], 0),
            ([0.5, 0.5, -0.5], 1.0, [1.0, 0.0], 0), ([-0.5, 0.5, -0.5], 1.0, [0.0, 0.0], 0), ([-0.5, 0.5, 0.5], 1.0, [0.0, 1.0], 0),
            // Bottom (-Y)
            ([-0.5, -0.5, -0.5], 0.5, [0.0, 1.0], 1), ([0.5, -0.5, -0.5], 0.5, [1.0, 1.0], 1), ([0.5, -0.5, 0.5], 0.5, [1.0, 0.0], 1),
            ([0.5, -0.5, 0.5], 0.5, [1.0, 0.0], 1), ([-0.5, -0.5, 0.5], 0.5, [0.0, 0.0], 1), ([-0.5, -0.5, -0.5], 0.5, [0.0, 1.0], 1),
            // North (-Z)
            ([0.5, -0.5, -0.5], 0.8, [0.0, 1.0], 2), ([-0.5, -0.5, -0.5], 0.8, [1.0, 1.0], 2), ([-0.5, 0.5, -0.5], 0.8, [1.0, 0.0], 2),
            ([-0.5, 0.5, -0.5], 0.8, [1.0, 0.0], 2), ([0.5, 0.5, -0.5], 0.8, [0.0, 0.0], 2), ([0.5, -0.5, -0.5], 0.8, [0.0, 1.0], 2),
            // South (+Z)
            ([-0.5, -0.5, 0.5], 0.8, [0.0, 1.0], 2), ([0.5, -0.5, 0.5], 0.8, [1.0, 1.0], 2), ([0.5, 0.5, 0.5], 0.8, [1.0, 0.0], 2),
            ([0.5, 0.5, 0.5], 0.8, [1.0, 0.0], 2), ([-0.5, 0.5, 0.5], 0.8, [0.0, 0.0], 2), ([-0.5, -0.5, 0.5], 0.8, [0.0, 1.0], 2),
            // West (-X)
            ([-0.5, -0.5, -0.5], 0.65, [0.0, 1.0], 2), ([-0.5, -0.5, 0.5], 0.65, [1.0, 1.0], 2), ([-0.5, 0.5, 0.5], 0.65, [1.0, 0.0], 2),
            ([-0.5, 0.5, 0.5], 0.65, [1.0, 0.0], 2), ([-0.5, 0.5, -0.5], 0.65, [0.0, 0.0], 2), ([-0.5, -0.5, -0.5], 0.65, [0.0, 1.0], 2),
            // East (+X)
            ([0.5, -0.5, 0.5], 0.65, [0.0, 1.0], 2), ([0.5, -0.5, -0.5], 0.65, [1.0, 1.0], 2), ([0.5, 0.5, -0.5], 0.65, [1.0, 0.0], 2),
            ([0.5, 0.5, -0.5], 0.65, [1.0, 0.0], 2), ([0.5, 0.5, 0.5], 0.65, [0.0, 0.0], 2), ([0.5, -0.5, 0.5], 0.65, [0.0, 1.0], 2),
        ];

        let mut verts = Vec::with_capacity(drops.len() * 36);
        for drop in drops {
            let block = drop.item.as_block().unwrap_or(BlockId::Stone);
            let uv_top = self.atlas.get_uv(block, BlockFace::Top);
            let uv_bot = self.atlas.get_uv(block, BlockFace::Bottom);
            let uv_side = self.atlas.get_uv(block, BlockFace::South);

            let bob = (drop.age * 3.5).sin() * 0.06 + 0.06;
            let rot = Quat::from_rotation_y(drop.spin_angle);
            let center = drop.position + Vec3::new(0.0, bob, 0.0);

            for &(corner, shade, corner_uv, face_kind) in &UNIT_CUBE {
                let rect = match face_kind {
                    0 => uv_top,
                    1 => uv_bot,
                    _ => uv_side,
                };
                let p = center + (rot * (Vec3::from(corner) * 0.28));
                verts.push(Vertex {
                    position: p.to_array(),
                    shade,
                    atlas_uv: [
                        if corner_uv[0] < 0.5 {
                            rect.u_min
                        } else {
                            rect.u_max
                        },
                        if corner_uv[1] < 0.5 {
                            rect.v_min
                        } else {
                            rect.v_max
                        },
                    ],
                    local_uv: [0.5, 0.5],
                    hurt_flash: 0.0,
                });
            }
        }

        gl.bind_buffer(glow::ARRAY_BUFFER, Some(self.drop_vbo));
        let bytes = std::slice::from_raw_parts(
            verts.as_ptr() as *const u8,
            verts.len() * std::mem::size_of::<Vertex>(),
        );
        gl.buffer_data_u8_slice(glow::ARRAY_BUFFER, bytes, glow::DYNAMIC_DRAW);
        gl.uniform_matrix_4_f32_slice(self.u_mvp_loc.as_ref(), false, &mvp.to_cols_array());
        gl.draw_arrays(glow::TRIANGLES, 0, verts.len() as i32);
    }

    unsafe fn render_entities(&self, gl: &glow::Context, mvp: Mat4, entities: &[Entity]) {
        if entities.is_empty() {
            return;
        }
        gl.use_program(Some(self.program));
        gl.bind_vertex_array(Some(self.drop_vao));

        #[rustfmt::skip]
        const UNIT_CUBE: [([f32; 3], f32, [f32; 2]); 36] = [
            ([-0.5, 0.5, 0.5], 1.0, [0.0, 1.0]), ([0.5, 0.5, 0.5], 1.0, [1.0, 1.0]), ([0.5, 0.5, -0.5], 1.0, [1.0, 0.0]),
            ([0.5, 0.5, -0.5], 1.0, [1.0, 0.0]), ([-0.5, 0.5, -0.5], 1.0, [0.0, 0.0]), ([-0.5, 0.5, 0.5], 1.0, [0.0, 1.0]),
            ([-0.5, -0.5, -0.5], 0.5, [0.0, 1.0]), ([0.5, -0.5, -0.5], 0.5, [1.0, 1.0]), ([0.5, -0.5, 0.5], 0.5, [1.0, 0.0]),
            ([0.5, -0.5, 0.5], 0.5, [1.0, 0.0]), ([-0.5, -0.5, 0.5], 0.5, [0.0, 0.0]), ([-0.5, -0.5, -0.5], 0.5, [0.0, 1.0]),
            ([0.5, -0.5, -0.5], 0.8, [0.0, 1.0]), ([-0.5, -0.5, -0.5], 0.8, [1.0, 1.0]), ([-0.5, 0.5, -0.5], 0.8, [1.0, 0.0]),
            ([-0.5, 0.5, -0.5], 0.8, [1.0, 0.0]), ([0.5, 0.5, -0.5], 0.8, [0.0, 0.0]), ([0.5, -0.5, -0.5], 0.8, [0.0, 1.0]),
            ([-0.5, -0.5, 0.5], 0.8, [0.0, 1.0]), ([0.5, -0.5, 0.5], 0.8, [1.0, 1.0]), ([0.5, 0.5, 0.5], 0.8, [1.0, 0.0]),
            ([0.5, 0.5, 0.5], 0.8, [1.0, 0.0]), ([-0.5, 0.5, 0.5], 0.8, [0.0, 0.0]), ([-0.5, -0.5, 0.5], 0.8, [0.0, 1.0]),
            ([-0.5, -0.5, -0.5], 0.65, [0.0, 1.0]), ([-0.5, -0.5, 0.5], 0.65, [1.0, 1.0]), ([-0.5, 0.5, 0.5], 0.65, [1.0, 0.0]),
            ([-0.5, 0.5, 0.5], 0.65, [1.0, 0.0]), ([-0.5, 0.5, -0.5], 0.65, [0.0, 0.0]), ([-0.5, -0.5, -0.5], 0.65, [0.0, 1.0]),
            ([0.5, -0.5, 0.5], 0.65, [0.0, 1.0]), ([0.5, -0.5, -0.5], 0.65, [1.0, 1.0]), ([0.5, 0.5, -0.5], 0.65, [1.0, 0.0]),
            ([0.5, 0.5, -0.5], 0.65, [1.0, 0.0]), ([0.5, 0.5, 0.5], 0.65, [0.0, 0.0]), ([0.5, -0.5, 0.5], 0.65, [0.0, 1.0]),
        ];

        let mut verts = Vec::with_capacity(entities.len() * 36 * 6);

        let mut push_box = |base_pos: Vec3,
                            rot_y: Quat,
                            local_offset: Vec3,
                            part_rot: Quat,
                            size: Vec3,
                            block_tex: BlockId,
                            hurt_flash: f32| {
            let rect = self.atlas.get_uv(block_tex, BlockFace::South);
            let world_offset = base_pos + (rot_y * local_offset);
            let full_rot = rot_y * part_rot;
            for &(corner, shade, corner_uv) in &UNIT_CUBE {
                let p = world_offset + (full_rot * (Vec3::from(corner) * size));
                verts.push(Vertex {
                    position: p.to_array(),
                    shade: shade * hurt_flash,
                    atlas_uv: [
                        if corner_uv[0] < 0.5 {
                            rect.u_min
                        } else {
                            rect.u_max
                        },
                        if corner_uv[1] < 0.5 {
                            rect.v_min
                        } else {
                            rect.v_max
                        },
                    ],
                    local_uv: [0.5, 0.5],
                    hurt_flash: 0.0,
                });
            }
        };

        for ent in entities {
            // Alinha yaw de forma que +X local aponte na direção de movimento
            let rot_y = Quat::from_rotation_y(-ent.yaw);

            let hurt_flash = if ent.health.is_invulnerable() {
                let pulse = (ent.health.invulnerability_timer * 24.0).sin().abs();
                0.45 + 0.25 * pulse
            } else {
                0.0
            };
            let swing = ent.walk_anim_phase.sin() * 0.45;

            match ent.kind {
                MobKind::Pig => {
                    let skin = BlockId::Dirt;
                    // Tronco
                    push_box(
                        ent.position,
                        rot_y,
                        Vec3::new(0.0, 0.52, 0.0),
                        Quat::IDENTITY,
                        Vec3::new(0.95, 0.48, 0.52),
                        skin,
                        hurt_flash,
                    );
                    // Cabeça
                    push_box(
                        ent.position,
                        rot_y,
                        Vec3::new(0.55, 0.62, 0.0),
                        Quat::IDENTITY,
                        Vec3::new(0.42, 0.42, 0.42),
                        skin,
                        hurt_flash,
                    );
                    // 4 Patas
                    push_box(
                        ent.position,
                        rot_y,
                        Vec3::new(0.30, 0.16, 0.16),
                        Quat::from_rotation_z(swing),
                        Vec3::new(0.18, 0.32, 0.18),
                        skin,
                        hurt_flash,
                    );
                    push_box(
                        ent.position,
                        rot_y,
                        Vec3::new(0.30, 0.16, -0.16),
                        Quat::from_rotation_z(-swing),
                        Vec3::new(0.18, 0.32, 0.18),
                        skin,
                        hurt_flash,
                    );
                    push_box(
                        ent.position,
                        rot_y,
                        Vec3::new(-0.30, 0.16, 0.16),
                        Quat::from_rotation_z(-swing),
                        Vec3::new(0.18, 0.32, 0.18),
                        skin,
                        hurt_flash,
                    );
                    push_box(
                        ent.position,
                        rot_y,
                        Vec3::new(-0.30, 0.16, -0.16),
                        Quat::from_rotation_z(swing),
                        Vec3::new(0.18, 0.32, 0.18),
                        skin,
                        hurt_flash,
                    );
                }
                MobKind::Sheep => {
                    let wool = BlockId::Sand;
                    let face = BlockId::Wood;
                    // Lã (Tronco)
                    push_box(
                        ent.position,
                        rot_y,
                        Vec3::new(0.0, 0.72, 0.0),
                        Quat::IDENTITY,
                        Vec3::new(1.05, 0.62, 0.62),
                        wool,
                        hurt_flash,
                    );
                    // Cabeça
                    push_box(
                        ent.position,
                        rot_y,
                        Vec3::new(0.60, 0.88, 0.0),
                        Quat::IDENTITY,
                        Vec3::new(0.38, 0.38, 0.38),
                        face,
                        hurt_flash,
                    );
                    // 4 Pernas
                    push_box(
                        ent.position,
                        rot_y,
                        Vec3::new(0.32, 0.24, 0.18),
                        Quat::from_rotation_z(swing),
                        Vec3::new(0.18, 0.48, 0.18),
                        face,
                        hurt_flash,
                    );
                    push_box(
                        ent.position,
                        rot_y,
                        Vec3::new(0.32, 0.24, -0.18),
                        Quat::from_rotation_z(-swing),
                        Vec3::new(0.18, 0.48, 0.18),
                        face,
                        hurt_flash,
                    );
                    push_box(
                        ent.position,
                        rot_y,
                        Vec3::new(-0.32, 0.24, 0.18),
                        Quat::from_rotation_z(-swing),
                        Vec3::new(0.18, 0.48, 0.18),
                        face,
                        hurt_flash,
                    );
                    push_box(
                        ent.position,
                        rot_y,
                        Vec3::new(-0.32, 0.24, -0.18),
                        Quat::from_rotation_z(swing),
                        Vec3::new(0.18, 0.48, 0.18),
                        face,
                        hurt_flash,
                    );
                }
                MobKind::Zombie => {
                    let head_tex = BlockId::Leaves;
                    let torso_tex = BlockId::Grass;
                    let legs_tex = BlockId::Stone;
                    // Cabeça
                    push_box(
                        ent.position,
                        rot_y,
                        Vec3::new(0.0, 1.56, 0.0),
                        Quat::IDENTITY,
                        Vec3::new(0.46, 0.46, 0.46),
                        head_tex,
                        hurt_flash,
                    );
                    // Tronco
                    push_box(
                        ent.position,
                        rot_y,
                        Vec3::new(0.0, 1.02, 0.0),
                        Quat::IDENTITY,
                        Vec3::new(0.28, 0.62, 0.50),
                        torso_tex,
                        hurt_flash,
                    );
                    // Braços estendidos para frente (+X)
                    push_box(
                        ent.position,
                        rot_y,
                        Vec3::new(0.32, 1.20, 0.34),
                        Quat::IDENTITY,
                        Vec3::new(0.62, 0.20, 0.20),
                        head_tex,
                        hurt_flash,
                    );
                    push_box(
                        ent.position,
                        rot_y,
                        Vec3::new(0.32, 1.20, -0.34),
                        Quat::IDENTITY,
                        Vec3::new(0.62, 0.20, 0.20),
                        head_tex,
                        hurt_flash,
                    );
                    // Pernas articuladas
                    push_box(
                        ent.position,
                        rot_y,
                        Vec3::new(0.0, 0.36, 0.13),
                        Quat::from_rotation_z(swing),
                        Vec3::new(0.22, 0.72, 0.22),
                        legs_tex,
                        hurt_flash,
                    );
                    push_box(
                        ent.position,
                        rot_y,
                        Vec3::new(0.0, 0.36, -0.13),
                        Quat::from_rotation_z(-swing),
                        Vec3::new(0.22, 0.72, 0.22),
                        legs_tex,
                        hurt_flash,
                    );
                }
            }
        }

        gl.bind_buffer(glow::ARRAY_BUFFER, Some(self.drop_vbo));
        let bytes = std::slice::from_raw_parts(
            verts.as_ptr() as *const u8,
            verts.len() * std::mem::size_of::<Vertex>(),
        );
        gl.buffer_data_u8_slice(glow::ARRAY_BUFFER, bytes, glow::DYNAMIC_DRAW);
        gl.uniform_matrix_4_f32_slice(self.u_mvp_loc.as_ref(), false, &mvp.to_cols_array());
        gl.draw_arrays(glow::TRIANGLES, 0, verts.len() as i32);
    }
}
