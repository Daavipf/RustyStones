mod components;
mod ecs;
mod items;
mod math;
mod platform;
mod render;
mod systems;
mod voxel;

use ecs::{Schedule, Stage, World};
use glfw::Context;
use items::RecipeCatalog;
use platform::{InputState, PlatformWindow, Time};
use render::WorldTime;
use systems::{
    chunk_gen::{init_chunks_system, rebuild_dirty_chunks_system, update_chunk_pipeline_system},
    debug::{debug_hud_toggle_system, DebugHudState},
    drops::drop_item_system,
    game_state::{game_state_system, sync_cursor_mode_system, GameState},
    input::{poll_input_system, swap_buffers_system},
    interaction::{block_interaction_system, init_overlay_system, BlockInteraction},
    inventory::{init_ui_renderer_system, inventory_system},
    mob::{mob_ai_system, mob_physics_system, spawn_initial_mobs_system},
    player::{
        player_movement_system, player_physics_system, spawn_player_system,
        update_player_camera_system,
    },
    render::{init_renderer_system, render_world_system},
    vitals::vitals_system,
};
use voxel::{VoxelWorld, WorldGenPipeline};

fn main() {
    let platform = PlatformWindow::new(1280, 720, "Rusty Stones");
    let now = platform.glfw.get_time();

    let mut world = World::new();
    world.insert_resource(platform);
    world.insert_resource(InputState::new(1280, 720));
    world.insert_resource(Time::new(now));
    world.insert_resource(GameState::default());
    world.insert_resource(VoxelWorld::new());
    world.insert_resource(WorldGenPipeline::new(202608));
    world.insert_resource(BlockInteraction::default());
    world.insert_resource(WorldTime::default());
    world.insert_resource(DebugHudState::default());
    world.insert_resource(RecipeCatalog::load());

    let mut schedule = Schedule::new();
    schedule.add_system(Stage::Startup, init_renderer_system);
    schedule.add_system(Stage::Startup, init_overlay_system);
    schedule.add_system(Stage::Startup, init_ui_renderer_system);
    schedule.add_system(Stage::Startup, init_chunks_system);
    schedule.add_system(Stage::Startup, spawn_player_system);
    schedule.add_system(Stage::Startup, spawn_initial_mobs_system);

    schedule.add_system(Stage::Input, poll_input_system);

    schedule.add_system(Stage::Update, debug_hud_toggle_system);
    schedule.add_system(Stage::Update, inventory_system);
    schedule.add_system(Stage::Update, game_state_system);
    schedule.add_system(Stage::Update, player_movement_system);
    schedule.add_system(Stage::Update, player_physics_system);
    schedule.add_system(Stage::Update, mob_ai_system);
    schedule.add_system(Stage::Update, mob_physics_system);
    schedule.add_system(Stage::Update, vitals_system);
    schedule.add_system(Stage::Update, update_player_camera_system);
    schedule.add_system(Stage::Update, block_interaction_system);
    schedule.add_system(Stage::Update, drop_item_system);
    schedule.add_system(Stage::Update, update_chunk_pipeline_system);
    schedule.add_system(Stage::Update, rebuild_dirty_chunks_system);
    schedule.add_system(Stage::Update, sync_cursor_mode_system);

    schedule.add_system(Stage::Render, render_world_system);
    schedule.add_system(Stage::Render, swap_buffers_system);

    schedule.run_stage(Stage::Startup, &mut world);

    while !world.resource::<PlatformWindow>().window.should_close() {
        schedule.run_stage(Stage::Input, &mut world);
        schedule.run_stage(Stage::Update, &mut world);
        schedule.run_stage(Stage::Render, &mut world);
    }
}
