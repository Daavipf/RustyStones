use glfw::{CursorMode, Key, MouseButton};

use crate::components::{
    CameraPerspective, Collider, DropItem, FallTracker, Health, Hunger, Mob, Player, PlayerCamera,
    RiggedPose, Transform, Velocity,
};
use crate::ecs::{Entity, World};
use crate::items::PlayerInventory;
use crate::math::Vec3;
use crate::platform::{InputState, PlatformWindow};
use crate::render::{compute_menu_buttons, MenuAction, WorldTime};
use crate::systems::chunk_gen::init_chunks_system;
use crate::systems::interaction::BlockInteraction;
use crate::systems::mob::spawn_initial_mobs_system;
use crate::voxel::{VoxelWorld, CHUNK_HEIGHT};

#[derive(Copy, Clone, Eq, PartialEq, Debug)]
pub enum GameMode {
    MainMenu,
    Playing,
    Paused,
    GameOver,
}

pub struct GameState {
    pub mode: GameMode,
    pub seed_input: String,
    pub menu_pan_angle: f32,
}

impl Default for GameState {
    fn default() -> Self {
        Self {
            mode: GameMode::MainMenu,
            seed_input: "202608".to_string(),
            menu_pan_angle: 0.0,
        }
    }
}

impl GameState {
    #[inline]
    pub fn is_playing(&self) -> bool {
        self.mode == GameMode::Playing
    }

    pub fn parsed_seed(&self) -> u64 {
        let trimmed = self.seed_input.trim();
        if trimmed.is_empty() {
            return 202608;
        }
        if let Ok(num) = trimmed.parse::<u64>() {
            return num;
        }
        // Hash FNV-1a 64-bit determinístico para seeds alfanuméricas
        let mut hash: u64 = 0xcbf29ce484222325;
        for b in trimmed.as_bytes() {
            hash ^= *b as u64;
            hash = hash.wrapping_mul(0x100000001b3);
        }
        hash
    }
}

/// Gerencia transições de estado (MainMenu -> Playing -> Paused -> GameOver),
/// input textual de seed, criação/reset de mundo e respawn.
pub fn game_state_system(world: &mut World) {
    let mode = world.resource::<GameState>().mode;

    let (
        esc_pressed,
        enter_pressed,
        backspace_pressed,
        left_click,
        cursor_pos,
        screen_size,
        typed_chars,
    ) = {
        let input = world.resource::<InputState>();
        (
            input.is_key_just_pressed(Key::Escape),
            input.is_key_just_pressed(Key::Enter) || input.is_key_just_pressed(Key::KpEnter),
            input.is_key_just_pressed(Key::Backspace),
            input.is_mouse_just_pressed(MouseButton::Button1),
            input.cursor_pos,
            input.framebuffer_size,
            input.typed_chars.clone(),
        )
    };

    let sw = screen_size.0 as f32;
    let sh = screen_size.1 as f32;

    match mode {
        GameMode::MainMenu => {
            let state = world.resource_mut::<GameState>();
            for ch in typed_chars {
                if state.seed_input.len() < 18
                    && (ch.is_ascii_alphanumeric() || ch == '-' || ch == '_')
                {
                    state.seed_input.push(ch);
                }
            }
            if backspace_pressed {
                state.seed_input.pop();
            }

            let mut create_world = enter_pressed;
            let mut quit_game = false;

            if left_click {
                let buttons = compute_menu_buttons(sw, sh, GameMode::MainMenu);
                for btn in buttons {
                    if btn.contains(cursor_pos.0, cursor_pos.1) {
                        match btn.action {
                            MenuAction::CreateWorld => create_world = true,
                            MenuAction::Quit => quit_game = true,
                            _ => {}
                        }
                    }
                }
            }

            if quit_game {
                world
                    .resource_mut::<PlatformWindow>()
                    .window
                    .set_should_close(true);
            } else if create_world {
                let seed = world.resource::<GameState>().parsed_seed();
                reset_world_for_new_game(world, seed);
                world.resource_mut::<GameState>().mode = GameMode::Playing;
            }
        }

        GameMode::Playing => {
            let inv_open = world
                .get_storage::<Player>()
                .and_then(|p| p.iter().next().map(|(e, _)| e))
                .and_then(|pe| {
                    world
                        .get_storage::<PlayerInventory>()
                        .and_then(|s| s.get(pe))
                })
                .is_some_and(|inv| inv.mode.is_open());

            // Só pausa com ESC se o inventário/bancada não tiver acabado de consumir o ESC
            if esc_pressed && !inv_open {
                world.resource_mut::<GameState>().mode = GameMode::Paused;
            }
        }

        GameMode::Paused => {
            if esc_pressed {
                world.resource_mut::<GameState>().mode = GameMode::Playing;
                return;
            }

            if left_click {
                let buttons = compute_menu_buttons(sw, sh, GameMode::Paused);
                for btn in buttons {
                    if btn.contains(cursor_pos.0, cursor_pos.1) {
                        match btn.action {
                            MenuAction::Resume => {
                                world.resource_mut::<GameState>().mode = GameMode::Playing;
                            }
                            MenuAction::ReturnToMenu => {
                                close_player_inventory(world);
                                world.resource_mut::<GameState>().mode = GameMode::MainMenu;
                            }
                            _ => {}
                        }
                    }
                }
            }
        }

        GameMode::GameOver => {
            if left_click {
                let buttons = compute_menu_buttons(sw, sh, GameMode::GameOver);
                for btn in buttons {
                    if btn.contains(cursor_pos.0, cursor_pos.1) {
                        match btn.action {
                            MenuAction::Respawn => {
                                respawn_player(world);
                                world.resource_mut::<GameState>().mode = GameMode::Playing;
                            }
                            MenuAction::ReturnToMenu => {
                                respawn_player(world);
                                world.resource_mut::<GameState>().mode = GameMode::MainMenu;
                            }
                            _ => {}
                        }
                    }
                }
            }
        }
    }
}

/// Sincroniza automaticamente o cursor do GLFW com o estado atual do jogo e da UI.
pub fn sync_cursor_mode_system(world: &mut World) {
    let mode = world.resource::<GameState>().mode;
    let inv_open = world
        .get_storage::<Player>()
        .and_then(|p| p.iter().next().map(|(e, _)| e))
        .and_then(|pe| {
            world
                .get_storage::<PlayerInventory>()
                .and_then(|s| s.get(pe))
        })
        .is_some_and(|inv| inv.mode.is_open());

    let desired_cursor = if mode == GameMode::Playing && !inv_open {
        CursorMode::Disabled
    } else {
        CursorMode::Normal
    };

    let platform = world.resource_mut::<PlatformWindow>();
    if platform.window.get_cursor_mode() != desired_cursor {
        platform.window.set_cursor_mode(desired_cursor);
        world.resource_mut::<InputState>().last_cursor = None;
    }
}

fn reset_world_for_new_game(world: &mut World, seed: u64) {
    // 1. Remove entidades de chunks, mobs e drops antigos
    let old_chunk_entities: Vec<Entity> = world
        .resource::<VoxelWorld>()
        .chunks
        .values()
        .copied()
        .collect();
    for e in old_chunk_entities {
        world.despawn(e);
    }

    let old_mobs: Vec<Entity> = world
        .get_storage::<Mob>()
        .map(|s| s.iter().map(|(e, _)| e).collect())
        .unwrap_or_default();
    for e in old_mobs {
        world.despawn(e);
    }

    let old_drops: Vec<Entity> = world
        .get_storage::<DropItem>()
        .map(|s| s.iter().map(|(e, _)| e).collect())
        .unwrap_or_default();
    for e in old_drops {
        world.despawn(e);
    }

    // 2. Reconstrói VoxelWorld com a nova seed e reinicia tempo/interação
    world.resource_mut::<VoxelWorld>().reset_with_seed(seed);
    *world.resource_mut::<WorldTime>() = WorldTime::default();
    *world.resource_mut::<BlockInteraction>() = BlockInteraction::default();

    init_chunks_system(world);
    spawn_initial_mobs_system(world);

    // 3. Reposiciona jogador e reseta inventário/vitais
    respawn_player(world);
    if let Some(pe) = world
        .get_storage::<Player>()
        .and_then(|s| s.iter().next().map(|(e, _)| e))
    {
        if let Some(inv) = world
            .get_storage_mut::<PlayerInventory>()
            .and_then(|s| s.get_mut(pe))
        {
            *inv = PlayerInventory::default();
        }
    }
}

pub fn respawn_player(world: &mut World) {
    let Some(player_entity) = world
        .get_storage::<Player>()
        .and_then(|s| s.iter().next().map(|(e, _)| e))
    else {
        return;
    };

    let spawn_x = 8.0;
    let spawn_z = 8.0;
    let mut spawn_y = 32.0;
    {
        let vw = world.resource::<VoxelWorld>();
        for y in (0..CHUNK_HEIGHT as i32).rev() {
            if vw.get_block(spawn_x as i32, y, spawn_z as i32).is_solid() {
                spawn_y = (y + 1) as f32;
                break;
            }
        }
    }

    if let Some(t) = world
        .get_storage_mut::<Transform>()
        .and_then(|s| s.get_mut(player_entity))
    {
        t.position = Vec3::new(spawn_x, spawn_y, spawn_z);
        t.yaw = -90.0;
        t.pitch = 0.0;
    }
    if let Some(v) = world
        .get_storage_mut::<Velocity>()
        .and_then(|s| s.get_mut(player_entity))
    {
        v.linear = Vec3::default();
    }
    if let Some(c) = world
        .get_storage_mut::<Collider>()
        .and_then(|s| s.get_mut(player_entity))
    {
        c.sneaking = false;
        c.on_ground = false;
        c.half_extents.y = c.standing_height * 0.5;
    }
    if let Some(cam) = world
        .get_storage_mut::<PlayerCamera>()
        .and_then(|s| s.get_mut(player_entity))
    {
        cam.perspective = CameraPerspective::FirstPerson;
        cam.current_distance = 0.0;
        cam.target_distance = 0.0;
        cam.current_eye_height = cam.eye_offset_standing;
        cam.computed_eye = Vec3::new(spawn_x, spawn_y + cam.eye_offset_standing, spawn_z);
        cam.computed_target = Vec3::new(spawn_x, spawn_y + cam.eye_offset_standing, spawn_z - 1.0);
    }
    if let Some(h) = world
        .get_storage_mut::<Health>()
        .and_then(|s| s.get_mut(player_entity))
    {
        *h = Health::new(20.0);
        h.invuln_timer = 1.5;
    }
    if let Some(hg) = world
        .get_storage_mut::<Hunger>()
        .and_then(|s| s.get_mut(player_entity))
    {
        *hg = Hunger::default();
    }
    if let Some(f) = world
        .get_storage_mut::<FallTracker>()
        .and_then(|s| s.get_mut(player_entity))
    {
        *f = FallTracker::default();
    }
    if let Some(p) = world
        .get_storage_mut::<RiggedPose>()
        .and_then(|s| s.get_mut(player_entity))
    {
        *p = RiggedPose::default();
    }
    close_player_inventory(world);
}

fn close_player_inventory(world: &mut World) {
    if let Some(pe) = world
        .get_storage::<Player>()
        .and_then(|s| s.iter().next().map(|(e, _)| e))
    {
        if let Some(inv) = world
            .get_storage_mut::<PlayerInventory>()
            .and_then(|s| s.get_mut(pe))
        {
            inv.close_and_return_items();
        }
    }
}
