mod break_overlay;
mod chunk_pass;
mod dynamic_3d;
mod extruded_item;
mod first_person_hand;
mod gl_utils;
mod hud_gameplay;
mod hud_inventory;
mod hud_menus;
mod hud_primitives;
mod mob_models;
mod player_model;
mod shaders;
mod sky_pass;

pub use hud_primitives::{DebugOverlayInfo, UiRenderContext};
pub use sky_pass::SkyParams;

use std::collections::HashMap;
use std::path::Path;

use glam::{IVec3, Mat3, Mat4, Vec3};
use glow::HasContext;

use crate::application::game_state::GameState;
use crate::application::mesher::Vertex;
use crate::domain::block::BlockId;
use crate::domain::chunk::ChunkCoord;
use crate::domain::entity::Entity;
use crate::domain::inventory::{FoodType, ItemStack};
use crate::domain::item_drop::DroppedItem;
use crate::domain::player::{CameraMode, Player};
use crate::domain::ports::WorldAccess;
use crate::domain::texture_atlas::BlockFace;
use crate::infrastructure::texture_loader::{
    load_bitmap_font, AtlasBuilder, EntityTextureAtlas, TextureAtlas, UiAtlas,
};

use break_overlay::BreakOverlay;
use gl_utils::{
    configure_hud_attribs, configure_vertex_attribs, create_selection_box, link_program, GpuMesh,
};
use hud_gameplay::build_gameplay_hud_vertices;
use hud_menus::{build_game_over_vertices, build_main_menu_vertices, build_pause_menu_vertices};
use hud_primitives::HudVertex;
use shaders::{
    FRAGMENT_SHADER, HUD_FRAGMENT_SHADER, HUD_VERTEX_SHADER, LINE_FRAGMENT_SHADER,
    LINE_VERTEX_SHADER, VERTEX_SHADER,
};
use sky_pass::SkyPass;

/// Matrizes e posição da câmera para o frame atual.
#[derive(Debug, Clone, Copy)]
pub struct CameraMatrices {
    pub mvp: Mat4,
    pub sky_vp: Mat4,
    pub camera_pos: Vec3,
}

/// Parâmetros atmosféricos calculados pelo `WorldTime` e enviados aos shaders 3D.
#[derive(Debug, Clone, Copy)]
pub struct AtmosphereParams {
    /// Fator contínuo de luz solar (`0.0` noite profunda a `1.0` meio-dia).
    pub daylight: f32,
    /// Cor RGB normalizada (`0.0..=1.0`) da abóbada celeste e do `gl.clear_color`.
    pub sky_color: Vec3,
    /// Cor RGB normalizada (`0.0..=1.0`) do horizonte/névoa.
    pub fog_color: Vec3,
}

impl Default for AtmosphereParams {
    fn default() -> Self {
        Self {
            daylight: 1.0,
            sky_color: Vec3::new(0.47, 0.66, 1.00),
            fog_color: Vec3::new(0.70, 0.82, 0.98),
        }
    }
}

pub struct GlRenderer {
    program: glow::Program,
    u_mvp_loc: Option<glow::UniformLocation>,
    u_atlas_loc: Option<glow::UniformLocation>,
    u_daylight_loc: Option<glow::UniformLocation>,
    u_sky_color_loc: Option<glow::UniformLocation>,
    u_fog_color_loc: Option<glow::UniformLocation>,
    meshes: HashMap<ChunkCoord, GpuMesh>,
    pub atlas: TextureAtlas,
    pub entity_atlas: EntityTextureAtlas,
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
    hud_scratch: Vec<HudVertex>,
    dynamic_3d_scratch: Vec<Vertex>,
    food_meshes: HashMap<FoodType, Vec<Vertex>>,
    sky_pass: SkyPass,
    break_overlay: BreakOverlay,
}

impl GlRenderer {
    pub unsafe fn new(gl: &glow::Context) -> Result<Self, String> {
        let blocks_dir = Path::new("assets/textures/blocks");
        let items_dir = Path::new("assets/textures/items");
        let ui_dir = Path::new("assets/textures/ui");
        let entity_dir = Path::new("assets/textures/entity");

        let mut builder = AtlasBuilder::new();
        builder.detect_pack_resolution(blocks_dir);

        for tile in [
            "grass_top",
            "grass_side",
            "grass_side_overlay",
            "dirt",
            "stone",
            "sand",
            "wood_side",
            "wood_top",
            "leaves",
            "cactus_side",
            "cactus_top",
            "bedrock",
            "crafting_table_top",
            "crafting_table_side",
            "crafting_table_front",
        ] {
            builder.register_tile(tile, blocks_dir);
        }

        for item_tile in ["apple", "cooked_beef"] {
            builder.register_item_tile(item_tile, items_dir);
        }

        builder.map_all_faces(BlockId::Grass, "grass_side");
        builder.map_face(BlockId::Grass, BlockFace::Top, "grass_top");
        builder.map_face(BlockId::Grass, BlockFace::Bottom, "dirt");
        for side_face in [
            BlockFace::North,
            BlockFace::South,
            BlockFace::West,
            BlockFace::East,
        ] {
            builder.map_face_overlay(BlockId::Grass, side_face, "grass_side_overlay");
        }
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
        builder.map_all_faces(BlockId::CraftingTable, "crafting_table_side");
        builder.map_face(BlockId::CraftingTable, BlockFace::Top, "crafting_table_top");
        builder.map_face(BlockId::CraftingTable, BlockFace::Bottom, "wood_top");
        builder.map_face(
            BlockId::CraftingTable,
            BlockFace::South,
            "crafting_table_front",
        );
        builder.map_face(
            BlockId::CraftingTable,
            BlockFace::East,
            "crafting_table_front",
        );

        builder.map_food_item(FoodType::Apple, "apple");
        builder.map_food_item(FoodType::CookedBeef, "cooked_beef");

        let atlas = builder.build(gl)?;
        let entity_atlas = EntityTextureAtlas::load(gl, entity_dir)?;
        let font_texture = load_bitmap_font(gl, Path::new("assets/textures/font.png"))?;
        let ui_atlas = UiAtlas::load(gl, ui_dir)?;
        let food_meshes = HashMap::new();

        let program = link_program(gl, VERTEX_SHADER, FRAGMENT_SHADER)?;
        gl.enable(glow::DEPTH_TEST);
        gl.enable(glow::CULL_FACE);
        gl.cull_face(glow::BACK);
        gl.front_face(glow::CCW);

        let default_atmo = AtmosphereParams::default();
        gl.clear_color(
            default_atmo.sky_color.x,
            default_atmo.sky_color.y,
            default_atmo.sky_color.z,
            1.0,
        );

        let u_mvp_loc = gl.get_uniform_location(program, "u_mvp");
        let u_atlas_loc = gl.get_uniform_location(program, "u_atlas");
        let u_daylight_loc = gl.get_uniform_location(program, "u_daylight");
        let u_sky_color_loc = gl.get_uniform_location(program, "u_sky_color");
        let u_fog_color_loc = gl.get_uniform_location(program, "u_fog_color");

        let drop_vao = gl.create_vertex_array()?;
        let drop_vbo = gl.create_buffer()?;
        gl.bind_vertex_array(Some(drop_vao));
        gl.bind_buffer(glow::ARRAY_BUFFER, Some(drop_vbo));
        configure_vertex_attribs(gl);
        gl.bind_vertex_array(None);

        let line_program = link_program(gl, LINE_VERTEX_SHADER, LINE_FRAGMENT_SHADER)?;
        let line_u_mvp_loc = gl.get_uniform_location(line_program, "u_mvp");
        let (box_vao, box_vbo) = create_selection_box(gl)?;

        let hud_program = link_program(gl, HUD_VERTEX_SHADER, HUD_FRAGMENT_SHADER)?;
        let hud_u_ortho_loc = gl.get_uniform_location(hud_program, "u_ortho");
        let hud_u_atlas_loc = gl.get_uniform_location(hud_program, "u_atlas");
        let hud_u_font_loc = gl.get_uniform_location(hud_program, "u_font");
        let hud_u_ui_loc = gl.get_uniform_location(hud_program, "u_ui");

        let hud_vao = gl.create_vertex_array()?;
        let hud_vbo = gl.create_buffer()?;
        gl.bind_vertex_array(Some(hud_vao));
        gl.bind_buffer(glow::ARRAY_BUFFER, Some(hud_vbo));
        configure_hud_attribs(gl);
        gl.bind_vertex_array(None);

        let sky_pass = SkyPass::new(gl)?;
        let break_overlay = BreakOverlay::new(gl)?;

        Ok(Self {
            program,
            u_mvp_loc,
            u_atlas_loc,
            u_daylight_loc,
            u_sky_color_loc,
            u_fog_color_loc,
            meshes: HashMap::new(),
            atlas,
            entity_atlas,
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
            hud_scratch: Vec::with_capacity(2048),
            dynamic_3d_scratch: Vec::with_capacity(2048),
            food_meshes,
            sky_pass,
            break_overlay,
        })
    }

    pub fn panoramic_camera(
        spawn_focus: Vec3,
        orbit_time: f32,
        aspect_ratio: f32,
        fov_radians: f32,
    ) -> CameraMatrices {
        let angle = orbit_time * 0.16;
        let radius = 26.0;
        let height_offset = 14.0 + (orbit_time * 0.25).sin() * 2.5;
        let eye = Vec3::new(
            spawn_focus.x + angle.cos() * radius,
            spawn_focus.y + height_offset,
            spawn_focus.z + angle.sin() * radius,
        );
        let view = Mat4::look_at_rh(eye, spawn_focus + Vec3::new(0.0, 2.0, 0.0), Vec3::Y);
        let proj = Mat4::perspective_rh_gl(fov_radians, aspect_ratio.max(0.1), 0.1, 250.0);
        let sky_vp = proj * Mat4::from_mat3(Mat3::from_mat4(view));
        CameraMatrices {
            mvp: proj * view,
            sky_vp,
            camera_pos: eye,
        }
    }

    pub(super) fn food_extruded_mesh(&mut self, food: FoodType) -> Vec<Vertex> {
        if let Some(cached) = self.food_meshes.get(&food) {
            return cached.clone();
        }
        let generated = extruded_item::generate_food_template(&self.atlas, food);
        self.food_meshes.insert(food, generated.clone());
        generated
    }

    pub unsafe fn render(
        &mut self,
        gl: &glow::Context,
        camera: CameraMatrices,
        selected_block: Option<IVec3>,
        breaking: Option<(IVec3, f32)>,
        viewport_size: (f32, f32),
        ecs: &crate::ecs::World,
        player: &Player,
        held_stack: Option<ItemStack>,
        world: &impl WorldAccess,
        atmosphere: AtmosphereParams,
        sky: SkyParams,
        ui: &UiRenderContext<'_>,
    ) {
        let horizon_clear = atmosphere.fog_color.lerp(atmosphere.sky_color, 0.45);
        gl.clear_color(horizon_clear.x, horizon_clear.y, horizon_clear.z, 1.0);
        gl.clear(glow::COLOR_BUFFER_BIT | glow::DEPTH_BUFFER_BIT);

        self.sky_pass.draw_sky_and_celestials(gl, sky, atmosphere);
        self.draw_chunks(gl, camera.mvp, atmosphere);

        if ui.game_state != GameState::MainMenu {
            self.render_drops(gl, camera.mvp, ecs, world, atmosphere);
            self.render_entities(gl, camera.mvp, ecs, world, atmosphere);
            if player.camera_mode == CameraMode::ThirdPerson {
                self.render_player_third_person(
                    gl, camera.mvp, player, held_stack, world, atmosphere,
                );
            }
        }
        // ... restante inalterado ...

        if ui.game_state.should_render_gameplay_hud() {
            if let Some(pos) = selected_block {
                self.draw_selection_wireframe(gl, camera.mvp, pos);
            }
            if let Some((pos, progress)) = breaking {
                self.break_overlay.draw(gl, camera.mvp, pos, progress);
            }
        }

        self.sky_pass.draw_clouds(gl, camera.mvp, sky, atmosphere);

        if ui.game_state.should_render_gameplay_hud()
            && player.camera_mode == CameraMode::FirstPerson
        {
            self.render_first_person_hand(gl, viewport_size, player, held_stack, world, atmosphere);
        }

        self.render_2d_overlay(gl, viewport_size.0, viewport_size.1, ui);
        gl.bind_vertex_array(None);
    }

    unsafe fn render_2d_overlay(
        &mut self,
        gl: &glow::Context,
        width: f32,
        height: f32,
        ui: &UiRenderContext<'_>,
    ) {
        self.hud_scratch.clear();
        match ui.game_state {
            GameState::Playing => {
                build_gameplay_hud_vertices(
                    &mut self.hud_scratch,
                    &self.atlas,
                    &self.ui_atlas,
                    width,
                    height,
                    ui,
                );
            }
            GameState::MainMenu => {
                build_main_menu_vertices(&mut self.hud_scratch, width, height, ui);
            }
            GameState::Paused => {
                build_gameplay_hud_vertices(
                    &mut self.hud_scratch,
                    &self.atlas,
                    &self.ui_atlas,
                    width,
                    height,
                    ui,
                );
                build_pause_menu_vertices(&mut self.hud_scratch, width, height, ui.cursor_pos);
            }
            GameState::GameOver => {
                build_game_over_vertices(&mut self.hud_scratch, width, height, ui.cursor_pos);
            }
        }

        if self.hud_scratch.is_empty() {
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
            self.hud_scratch.as_ptr() as *const u8,
            self.hud_scratch.len() * std::mem::size_of::<HudVertex>(),
        );
        gl.buffer_data_u8_slice(glow::ARRAY_BUFFER, bytes, glow::DYNAMIC_DRAW);
        gl.draw_arrays(glow::TRIANGLES, 0, self.hud_scratch.len() as i32);

        gl.active_texture(glow::TEXTURE0);
        gl.disable(glow::BLEND);
        gl.enable(glow::CULL_FACE);
        gl.enable(glow::DEPTH_TEST);
    }
}
