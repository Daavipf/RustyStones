/*use std::collections::HashMap;
use std::path::Path;

use glam::{IVec3, Mat4, Quat, Vec3};
use glow::HasContext;

use crate::application::game_state::GameState;
use crate::application::launch_config::WorldLaunchConfig;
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
use crate::infrastructure::ui_menu::{
    GameOverLayout, MainMenuLayout, MenuButton, PauseMenuLayout, SeedInputFieldState,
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
    tex_mode: f32, // 0.0 = cor sólida, 1.0 = atlas de blocos, 2.0 = fonte bitmap, 3.0 = atlas UI
}

/// Dados consolidados de interface e estado passados para o pipeline 2D do `GlRenderer`.
pub struct UiRenderContext<'a> {
    pub game_state: GameState,
    pub inventory: &'a Inventory,
    pub inventory_open: bool,
    pub cursor_pos: (f32, f32),
    pub hud_debug_text: &'a str,
    pub health: f32,
    pub hunger: f32,
    pub eat_progress: f32,
    pub damage_flash: f32,
    pub launch_config: &'a WorldLaunchConfig,
    pub seed_field_state: &'a SeedInputFieldState,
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

        // 4. Pipeline HUD 2D (Ubershader: Cor + Atlas + Fonte Bitmap + UI Atlas)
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

    /// Calcula a matriz View-Projection panorâmica orbital utilizada no `GameState::MainMenu`,
    /// fazendo a câmera girar lentamente ao redor do ponto de spawn enquanto exibe o mundo 3D.
    pub fn panoramic_mvp(
        spawn_focus: Vec3,
        orbit_time: f32,
        aspect_ratio: f32,
        fov_radians: f32,
    ) -> Mat4 {
        let angle = orbit_time * 0.16;
        let radius = 26.0;
        let height_offset = 14.0 + (orbit_time * 0.25).sin() * 2.5;

        let eye = Vec3::new(
            spawn_focus.x + angle.cos() * radius,
            spawn_focus.y + height_offset,
            spawn_focus.z + angle.sin() * radius,
        );
        let target = spawn_focus + Vec3::new(0.0, 2.0, 0.0);

        let view = Mat4::look_at_rh(eye, target, Vec3::Y);
        let proj = Mat4::perspective_rh_gl(fov_radians, aspect_ratio.max(0.1), 0.1, 250.0);
        proj * view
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
        gl.enable_vertex_attrib_array(4);
        gl.vertex_attrib_pointer_f32(4, 1, glow::FLOAT, false, stride, 32);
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

    /// Libera todos os VAOs, VBOs e EBOs de chunks atualmente alocados na GPU.
    pub unsafe fn clear_all_chunk_meshes(&mut self, gl: &glow::Context) {
        for (_, gpu) in self.meshes.drain() {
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
        drops: &[DroppedItem],
        entities: &[Entity],
        ui: &UiRenderContext<'_>,
    ) {
        gl.clear(glow::COLOR_BUFFER_BIT | glow::DEPTH_BUFFER_BIT);

        // 1. Renderização do Mundo 3D (visível em Playing, MainMenu panorâmico, Paused e GameOver)
        gl.active_texture(glow::TEXTURE0);
        gl.bind_texture(glow::TEXTURE_2D, Some(self.atlas.texture));

        gl.use_program(Some(self.program));
        gl.uniform_1_i32(self.u_atlas_loc.as_ref(), 0);
        gl.uniform_matrix_4_f32_slice(self.u_mvp_loc.as_ref(), false, &mvp.to_cols_array());

        for gpu in self.meshes.values() {
            gl.bind_vertex_array(Some(gpu.vao));
            gl.draw_elements(glow::TRIANGLES, gpu.index_count, glow::UNSIGNED_INT, 0);
        }

        // Drops e entidades só aparecem quando há uma sessão de mundo ativa (não no MainMenu)
        if ui.game_state != GameState::MainMenu {
            self.render_drops(gl, mvp, drops);
            self.render_entities(gl, mvp, entities);
        }

        // Wireframe de seleção de bloco oculto quando o estado não for Playing
        let effective_selected = if ui.game_state.should_render_gameplay_hud() {
            selected_block
        } else {
            None
        };

        if let Some(pos) = effective_selected {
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

        // 2. Pipeline 2D unificado (HUD de gameplay + Telas de Estado/Menus)
        self.render_2d_overlay(gl, viewport_size.0, viewport_size.1, ui);
        gl.bind_vertex_array(None);
    }

    unsafe fn render_2d_overlay(
        &self,
        gl: &glow::Context,
        width: f32,
        height: f32,
        ui: &UiRenderContext<'_>,
    ) {
        let mut verts: Vec<HudVertex> = Vec::with_capacity(2048);

        match ui.game_state {
            GameState::Playing => {
                self.build_gameplay_hud_vertices(&mut verts, width, height, ui);
            }
            GameState::MainMenu => {
                self.build_main_menu_vertices(&mut verts, width, height, ui);
            }
            GameState::Paused => {
                // Desenha a HUD base congelada ao fundo e aplica a tela de Pausa por cima
                self.build_gameplay_hud_vertices(&mut verts, width, height, ui);
                self.build_pause_menu_vertices(&mut verts, width, height, ui.cursor_pos);
            }
            GameState::GameOver => {
                self.build_game_over_vertices(&mut verts, width, height, ui.cursor_pos);
            }
        }

        if verts.is_empty() {
            return;
        }

        gl.disable(glow::DEPTH_TEST);
        gl.disable(glow::CULL_FACE);
        gl.enable(glow::BLEND);
        gl.blend_func(glow::SRC_ALPHA, glow::ONE_MINUS_SRC_ALPHA);

        gl.active_texture(glow::TEXTURE0);
        gl.bind_texture(glow::TEXTURE_2D, Some(self.atlas.texture));
        gl.active_texture(glow::TEXTURE1);
        gl.bind_texture(glow::TEXTURE_2D, Some(self.font_texture));
        gl.active_texture(glow::TEXTURE2);
        gl.bind_texture(glow::TEXTURE_2D, Some(self.ui_atlas.texture));

        let ortho = Mat4::orthographic_rh_gl(0.0, width, height, 0.0, -1.0, 1.0);
        gl.use_program(Some(self.hud_program));
        gl.uniform_matrix_4_f32_slice(self.hud_u_ortho_loc.as_ref(), false, &ortho.to_cols_array());
        gl.uniform_1_i32(self.hud_u_atlas_loc.as_ref(), 0);
        gl.uniform_1_i32(self.hud_u_font_loc.as_ref(), 1);
        gl.uniform_1_i32(self.hud_u_ui_loc.as_ref(), 2);

        gl.bind_vertex_array(Some(self.hud_vao));
        gl.bind_buffer(glow::ARRAY_BUFFER, Some(self.hud_vbo));
        let bytes = std::slice::from_raw_parts(
            verts.as_ptr() as *const u8,
            verts.len() * std::mem::size_of::<HudVertex>(),
        );
        gl.buffer_data_u8_slice(glow::ARRAY_BUFFER, bytes, glow::DYNAMIC_DRAW);
        gl.draw_arrays(glow::TRIANGLES, 0, verts.len() as i32);

        gl.active_texture(glow::TEXTURE0);
        gl.disable(glow::BLEND);
        gl.enable(glow::CULL_FACE);
        gl.enable(glow::DEPTH_TEST);
    }

    #[inline]
    fn push_quad(
        verts: &mut Vec<HudVertex>,
        x: f32,
        y: f32,
        w: f32,
        h: f32,
        uv: [f32; 4],
        color: [f32; 4],
        tex_mode: f32,
    ) {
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
    }

    fn draw_text(
        verts: &mut Vec<HudVertex>,
        text: &str,
        mut x: f32,
        y: f32,
        scale: f32,
        color: [f32; 4],
    ) {
        let advance = 8.0 * scale;
        for byte in text.bytes() {
            if (32..127).contains(&byte) {
                let gx = (byte % 16) as f32 / 16.0;
                let gy = (byte / 16) as f32 / 8.0;
                let gw = 1.0 / 16.0;
                let gh = 1.0 / 8.0;
                Self::push_quad(
                    verts,
                    x + scale,
                    y + scale,
                    advance,
                    advance,
                    [gx, gy, gx + gw, gy + gh],
                    [0.0, 0.0, 0.0, color[3] * 0.75],
                    2.0,
                );
                Self::push_quad(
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
    }

    fn draw_centered_text(
        verts: &mut Vec<HudVertex>,
        text: &str,
        center_x: f32,
        y: f32,
        scale: f32,
        color: [f32; 4],
    ) {
        let text_w = text.len() as f32 * 8.0 * scale;
        Self::draw_text(
            verts,
            text,
            (center_x - text_w * 0.5).floor(),
            y.floor(),
            scale,
            color,
        );
    }

    fn draw_menu_button(
        verts: &mut Vec<HudVertex>,
        button: &MenuButton,
        cursor_pos: (f32, f32),
        accent_hover: [f32; 4],
    ) {
        let hovered = button.contains(cursor_pos.0, cursor_pos.1);
        let r = button.rect;

        // Borda externa
        let border_color = if hovered {
            [0.95, 0.95, 0.98, 1.0]
        } else {
            [0.45, 0.46, 0.52, 0.92]
        };
        Self::push_quad(
            verts,
            r.x - 2.0,
            r.y - 2.0,
            r.w + 4.0,
            r.h + 4.0,
            [0.0; 4],
            border_color,
            0.0,
        );

        // Fundo do botão (tex_mode = 0.0)
        let fill_color = if hovered {
            accent_hover
        } else {
            [0.16, 0.17, 0.21, 0.92]
        };
        Self::push_quad(verts, r.x, r.y, r.w, r.h, [0.0; 4], fill_color, 0.0);

        // Faixa sutil de brilho superior estilo Minecraft UI
        Self::push_quad(
            verts,
            r.x,
            r.y,
            r.w,
            3.0,
            [0.0; 4],
            [1.0, 1.0, 1.0, if hovered { 0.25 } else { 0.10 }],
            0.0,
        );

        // Texto centralizado no botão (tex_mode = 2.0)
        let scale = 2.0;
        let text_h = 8.0 * scale;
        let (cx, cy) = r.center();
        let text_color = if hovered {
            [1.0, 0.98, 0.72, 1.0]
        } else {
            [0.95, 0.95, 0.97, 1.0]
        };
        Self::draw_centered_text(
            verts,
            button.label,
            cx,
            cy - text_h * 0.5,
            scale,
            text_color,
        );
    }

    fn build_main_menu_vertices(
        &self,
        verts: &mut Vec<HudVertex>,
        width: f32,
        height: f32,
        ui: &UiRenderContext<'_>,
    ) {
        // Vinheta sutil sobre o mundo panorâmico para legibilidade dos controles
        Self::push_quad(
            verts,
            0.0,
            0.0,
            width,
            height,
            [0.0; 4],
            [0.04, 0.06, 0.10, 0.36],
            0.0,
        );

        let layout = MainMenuLayout::compute(width, height);

        // Título do jogo e subtítulo
        Self::draw_centered_text(
            verts,
            "RUSTCRAFT VOXEL",
            layout.title_pos.0,
            layout.title_pos.1,
            3.6,
            [0.96, 0.97, 1.0, 1.0],
        );
        Self::draw_centered_text(
            verts,
            "MOTOR VOXEL PROCEDURAL EM RUST & OPENGL",
            layout.subtitle_pos.0,
            layout.subtitle_pos.1,
            1.6,
            [0.78, 0.86, 0.95, 0.95],
        );

        // Rótulo da Seed
        Self::draw_text(
            verts,
            "SEED DO MUNDO (OPCIONAL):",
            layout.seed_label_pos.0,
            layout.seed_label_pos.1,
            1.6,
            [0.92, 0.93, 0.96, 0.95],
        );

        // Caixa de texto da Seed com destaque de foco e cursor piscante
        let sr = layout.seed_input_rect;
        let input_hovered = sr.contains(ui.cursor_pos.0, ui.cursor_pos.1);
        let focus_border = if ui.seed_field_state.is_focused {
            [0.36, 0.78, 0.44, 1.0]
        } else if input_hovered {
            [0.75, 0.78, 0.85, 0.95]
        } else {
            [0.42, 0.44, 0.50, 0.90]
        };

        Self::push_quad(
            verts,
            sr.x - 2.0,
            sr.y - 2.0,
            sr.w + 4.0,
            sr.h + 4.0,
            [0.0; 4],
            focus_border,
            0.0,
        );
        Self::push_quad(
            verts,
            sr.x,
            sr.y,
            sr.w,
            sr.h,
            [0.0; 4],
            [0.09, 0.10, 0.13, 0.94],
            0.0,
        );

        let display_seed = ui.seed_field_state.display_text(ui.launch_config);
        let text_scale = 2.0;
        let text_y = sr.y + (sr.h - 8.0 * text_scale) * 0.5;
        if display_seed.is_empty() {
            Self::draw_text(
                verts,
                "Seed padrao (42)...",
                sr.x + 12.0,
                text_y,
                text_scale,
                [0.52, 0.55, 0.62, 0.85],
            );
        } else {
            Self::draw_text(
                verts,
                &display_seed,
                sr.x + 12.0,
                text_y,
                text_scale,
                [1.0, 1.0, 1.0, 1.0],
            );
        }

        // Dica mostrando a seed numérica efetiva resolvida
        let resolved_hint = format!("SEED EFETIVA: {}", ui.launch_config.seed);
        Self::draw_text(
            verts,
            &resolved_hint,
            layout.seed_hint_pos.0,
            layout.seed_hint_pos.1,
            1.4,
            [0.75, 0.80, 0.88, 0.88],
        );

        // Botões interativos do MainMenu
        Self::draw_menu_button(
            verts,
            &layout.randomize_button,
            ui.cursor_pos,
            [0.26, 0.36, 0.52, 0.96],
        );
        Self::draw_menu_button(
            verts,
            &layout.play_button,
            ui.cursor_pos,
            [0.22, 0.52, 0.28, 0.96],
        );
        Self::draw_menu_button(
            verts,
            &layout.exit_button,
            ui.cursor_pos,
            [0.52, 0.22, 0.22, 0.96],
        );
    }

    fn build_pause_menu_vertices(
        &self,
        verts: &mut Vec<HudVertex>,
        width: f32,
        height: f32,
        cursor_pos: (f32, f32),
    ) {
        // Overlay escuro translúcido (alpha = 0.55) sobre o frame congelado do jogo
        Self::push_quad(
            verts,
            0.0,
            0.0,
            width,
            height,
            [0.0; 4],
            [0.0, 0.0, 0.0, 0.55],
            0.0,
        );

        let layout = PauseMenuLayout::compute(width, height);

        Self::draw_centered_text(
            verts,
            "JOGO PAUSADO",
            layout.title_pos.0,
            layout.title_pos.1,
            3.2,
            [1.0, 1.0, 1.0, 1.0],
        );

        Self::draw_menu_button(
            verts,
            &layout.resume_button,
            cursor_pos,
            [0.22, 0.50, 0.28, 0.96],
        );
        Self::draw_menu_button(
            verts,
            &layout.quit_to_menu_button,
            cursor_pos,
            [0.46, 0.26, 0.22, 0.96],
        );
    }

    fn build_game_over_vertices(
        &self,
        verts: &mut Vec<HudVertex>,
        width: f32,
        height: f32,
        cursor_pos: (f32, f32),
    ) {
        // Overlay vermelho translúcido ([0.45, 0.02, 0.02, 0.55])
        Self::push_quad(
            verts,
            0.0,
            0.0,
            width,
            height,
            [0.0; 4],
            [0.45, 0.02, 0.02, 0.55],
            0.0,
        );

        let layout = GameOverLayout::compute(width, height);

        Self::draw_centered_text(
            verts,
            "VOCE MORREU!",
            layout.title_pos.0,
            layout.title_pos.1,
            3.6,
            [1.0, 0.88, 0.88, 1.0],
        );
        Self::draw_centered_text(
            verts,
            "SEUS ITENS FORAM PERDIDOS NA QUEDA",
            layout.subtitle_pos.0,
            layout.subtitle_pos.1,
            1.6,
            [0.95, 0.72, 0.72, 0.95],
        );

        Self::draw_menu_button(
            verts,
            &layout.respawn_button,
            cursor_pos,
            [0.24, 0.52, 0.30, 0.96],
        );
        Self::draw_menu_button(
            verts,
            &layout.main_menu_button,
            cursor_pos,
            [0.36, 0.36, 0.42, 0.96],
        );
    }

    fn build_gameplay_hud_vertices(
        &self,
        verts: &mut Vec<HudVertex>,
        width: f32,
        height: f32,
        ui: &UiRenderContext<'_>,
    ) {
        let inventory = ui.inventory;
        let inventory_open = ui.inventory_open;
        let cursor_pos = ui.cursor_pos;

        // Helper para desenhar ícone + contador numérico de um ItemStack dentro de um slot
        let draw_stack_in_slot =
            |verts: &mut Vec<HudVertex>, sx: f32, sy: f32, size: f32, stack: ItemStack| {
                let pad = (size * 0.17).floor();
                let iw = size - pad * 2.0;
                if let Some(block) = stack.item.as_block() {
                    if block != BlockId::Air {
                        let uv = self.atlas.get_uv(block, BlockFace::South);
                        Self::push_quad(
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
                    Self::push_quad(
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
                    Self::draw_text(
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
        Self::draw_text(
            verts,
            ui.hud_debug_text,
            14.0,
            14.0,
            2.0,
            [1.0, 1.0, 1.0, 0.95],
        );

        // 2. Mira (Crosshair) centralizada (somente em Playing e com inventário fechado)
        if ui.game_state == GameState::Playing && !inventory_open {
            let cx = (width * 0.5).floor();
            let cy = (height * 0.5).floor();
            Self::push_quad(
                verts,
                cx - 9.0,
                cy - 1.0,
                18.0,
                2.0,
                [0.0; 4],
                [0.95, 0.95, 0.95, 0.85],
                0.0,
            );
            Self::push_quad(
                verts,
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

        Self::push_quad(
            verts,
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
                Self::push_quad(
                    verts,
                    sx - 3.0,
                    sy - 3.0,
                    slot_size + 6.0,
                    slot_size + 6.0,
                    [0.0; 4],
                    [1.0, 1.0, 1.0, 0.95],
                    0.0,
                );
            }

            Self::push_quad(
                verts,
                sx,
                sy,
                slot_size,
                slot_size,
                [0.0; 4],
                [0.18, 0.18, 0.22, 0.85],
                0.0,
            );

            if let Some(stack) = *slot_opt {
                draw_stack_in_slot(verts, sx, sy, slot_size, stack);
            }

            let slot_num = format!("{}", i + 1);
            Self::draw_text(
                verts,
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
                Self::draw_text(
                    verts,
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
        let hp_int = ui.health.ceil() as i32;
        let hunger_int = ui.hunger.ceil() as i32;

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
            Self::push_quad(
                verts,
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
            Self::push_quad(
                verts,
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
        if ui.eat_progress > 0.0 {
            let pb_w = 140.0;
            let pb_h = 8.0;
            let pb_x = ((width - pb_w) * 0.5).floor();
            let pb_y = (height * 0.5 + 24.0).floor();
            Self::push_quad(
                verts,
                pb_x,
                pb_y,
                pb_w,
                pb_h,
                [0.0; 4],
                [0.1, 0.1, 0.1, 0.8],
                0.0,
            );
            Self::push_quad(
                verts,
                pb_x + 1.0,
                pb_y + 1.0,
                (pb_w - 2.0) * ui.eat_progress,
                pb_h - 2.0,
                [0.0; 4],
                [0.95, 0.72, 0.2, 0.95],
                0.0,
            );
        }

        // Vinheta vermelha breve ao sofrer dano
        if ui.damage_flash > 0.0 {
            Self::push_quad(
                verts,
                0.0,
                0.0,
                width,
                height,
                [0.0; 4],
                [0.85, 0.05, 0.05, (ui.damage_flash * 0.35).min(0.35)],
                0.0,
            );
        }

        // 4. Painel Modal do Inventário (tecla E, apenas em Playing)
        if ui.game_state == GameState::Playing && inventory_open {
            Self::push_quad(
                verts,
                0.0,
                0.0,
                width,
                height,
                [0.0; 4],
                [0.0, 0.0, 0.0, 0.58],
                0.0,
            );

            let layout = InventoryLayout::compute(width, height);
            Self::push_quad(
                verts,
                layout.panel_x,
                layout.panel_y,
                layout.panel_w,
                layout.panel_h,
                [0.0; 4],
                [0.14, 0.14, 0.17, 0.96],
                0.0,
            );
            Self::draw_text(
                verts,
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
                Self::push_quad(verts, sx, sy, sw, sh, [0.0; 4], bg, 0.0);

                if let Some(stack) = inventory.slots[idx] {
                    draw_stack_in_slot(verts, sx, sy, sw, stack);
                }
            }

            // Tooltip com nome do item sob o cursor
            if inventory.cursor_stack.is_none() {
                if let Some(h_idx) = hovered {
                    if let Some(stack) = inventory.slots[h_idx] {
                        let name = stack.item.name();
                        Self::draw_text(
                            verts,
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
                    verts,
                    cursor_pos.0 - half,
                    cursor_pos.1 - half,
                    layout.slot_size,
                    cur_stack,
                );
            }
        }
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
                    hurt_flash,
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
*/*/
