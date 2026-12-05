mod application;
mod domain;
mod infrastructure;

use std::time::Instant;

use glam::{Mat4, Vec3};
use glfw::{Action, Context, CursorMode, Key, MouseButton, WindowEvent, WindowHint};
use glow::HasContext;

use application::game_state::GameState;
use application::launch_config::WorldLaunchConfig;
use application::mesher::build_chunk_mesh;
use application::world_service::WorldService;
use domain::block::BlockId;
use domain::entity::{EntityWorld, MobKind};
use domain::events::{EventBus, GameEvent};
use domain::inventory::{FoodType, Inventory, ItemCategory, ItemId};
use domain::item_drop::DropWorld;
use domain::physics::Aabb;
use domain::player::Player;
use domain::ports::{InputState, WorldAccess};
use domain::raycast::{raycast_target, RayTarget};
use infrastructure::procedural_generator::ProceduralWorldGenerator;
use infrastructure::renderer::{GlRenderer, InventoryLayout, UiRenderContext};
use infrastructure::ui_menu::{
    GameOverLayout, MainMenuLayout, MenuAction, PauseMenuLayout, SeedInputFieldState,
};

/// Constrói ou reinicia uma sessão completa de mundo a partir da `seed` informada:
/// - Limpa chunks antigos na RAM e libera VAOs/VBOs/EBOs antigos na GPU
/// - Pré-carrega chunks ao redor do ponto de spawn e envia as novas malhas à GPU
/// - Inicializa `Player`, `Inventory`, `DropWorld`, `EntityWorld` e `EventBus`
unsafe fn initialize_world_session(
    gl: &glow::Context,
    renderer: &mut GlRenderer,
    world: &mut WorldService<ProceduralWorldGenerator>,
    seed: u64,
) -> (Player, Vec3, Inventory, DropWorld, EntityWorld, EventBus) {
    let generator = ProceduralWorldGenerator::new(seed);
    let spawn_y = generator.surface_height_at(0, 0);
    let pig_y = generator.surface_height_at(4, 4);
    let sheep_y = generator.surface_height_at(-6, 3);
    let zombie_y = generator.surface_height_at(10, -8);

    let removed_coords = world.reset_with_generator(generator);
    for coord in removed_coords {
        renderer.remove_chunk_mesh(gl, coord);
    }

    let spawn_pos = Vec3::new(0.5, spawn_y, 0.5);
    let player = Player::new(spawn_pos);

    world.preload_around(player.position, 4);
    for coord in world.take_dirty_chunks() {
        if let Some(chunk) = world.get_chunk(coord) {
            let mesh = build_chunk_mesh(chunk, world, &renderer.atlas);
            renderer.upload_chunk_mesh(gl, coord, &mesh);
        }
    }

    let mut inventory = Inventory::new();
    inventory.add_item(ItemId::Food(FoodType::Apple), 4);
    inventory.add_item(ItemId::Food(FoodType::CookedBeef), 4);

    let drop_world = DropWorld::new();

    let mut entity_world = EntityWorld::new(seed);
    entity_world.spawn(MobKind::Pig, Vec3::new(4.5, pig_y, 4.5));
    entity_world.spawn(MobKind::Sheep, Vec3::new(-5.5, sheep_y, 3.5));
    entity_world.spawn(MobKind::Zombie, Vec3::new(10.5, zombie_y, -8.5));

    let game_events = EventBus::new();

    (
        player,
        spawn_pos,
        inventory,
        drop_world,
        entity_world,
        game_events,
    )
}

/// Sincroniza o modo do cursor GLFW com o estado atual da máquina de estados e do inventário.
fn sync_cursor_mode(
    window: &mut glfw::PWindow,
    game_state: GameState,
    inventory_open: bool,
    last_cursor: &mut Option<(f64, f64)>,
) {
    let desired = if game_state.requires_captured_cursor() && !inventory_open {
        CursorMode::Disabled
    } else {
        CursorMode::Normal
    };

    if window.get_cursor_mode() != desired {
        window.set_cursor_mode(desired);
        *last_cursor = None;
    }
}

fn main() {
    let mut glfw = glfw::init(glfw::fail_on_errors).expect("Falha ao inicializar GLFW");

    glfw.window_hint(WindowHint::ContextVersion(3, 3));
    glfw.window_hint(WindowHint::OpenGlProfile(glfw::OpenGlProfileHint::Core));
    #[cfg(not(target_os = "windows"))]
    glfw.window_hint(WindowHint::OpenGlForwardCompat(true));

    let (mut window, events) = glfw
        .create_window(
            1280,
            720,
            "Voxel Craft - Rust Pure",
            glfw::WindowMode::Windowed,
        )
        .expect("Falha ao criar janela");

    window.make_current();
    window.set_key_polling(true);
    window.set_char_polling(true);
    window.set_cursor_pos_polling(true);
    window.set_framebuffer_size_polling(true);
    window.set_mouse_button_polling(true);
    window.set_scroll_polling(true);
    window.set_focus_polling(true);

    // Inicia explicitamente em MainMenu com CursorMode::Normal
    let mut game_state = GameState::MainMenu;
    window.set_cursor_mode(CursorMode::Normal);
    glfw.set_swap_interval(glfw::SwapInterval::Sync(1)); // VSync 60 FPS

    // No Windows, Raw Input (WM_INPUT) melhora a precisão da câmera.
    // No Linux/X11, permanece desativado para evitar conflito de pointer warping.
    #[cfg(target_os = "windows")]
    if glfw.supports_raw_motion() {
        window.set_raw_mouse_motion(true);
    }

    let gl =
        unsafe { glow::Context::from_loader_function(|s| window.get_proc_address(s) as *const _) };
    let mut renderer = unsafe { GlRenderer::new(&gl).expect("Falha ao inicializar OpenGL") };

    let mut launch_config = WorldLaunchConfig::default();
    let mut seed_field_state = SeedInputFieldState::default();

    let mut world = WorldService::new(ProceduralWorldGenerator::new(launch_config.seed), 6);
    let (
        mut player,
        mut spawn_pos,
        mut inventory,
        mut drop_world,
        mut entity_world,
        mut game_events,
    ) = unsafe { initialize_world_session(&gl, &mut renderer, &mut world, launch_config.seed) };

    let mut hud_text = format!(
        "FPS: 60 | XYZ: {:.1}, {:.1}, {:.1}",
        player.position.x, player.position.y, player.position.z
    );
    let mut last_frame = Instant::now();
    let mut fps_timer = Instant::now();
    let mut frame_count = 0u32;
    let mut panoramic_time = 0.0_f32;
    let mut last_cursor: Option<(f64, f64)> = None;
    let mut viewport_size = (1280.0_f32, 720.0_f32);
    let mut inventory_open = false;
    let mut cursor_screen_pos = (640.0_f32, 360.0_f32);
    let mut damage_flash = 0.0_f32;

    while !window.should_close() {
        let now = Instant::now();
        let dt = (now - last_frame).as_secs_f32().min(0.05);
        last_frame = now;
        frame_count += 1;

        if now.duration_since(fps_timer).as_secs_f32() >= 0.5 {
            let fps = frame_count as f32 / now.duration_since(fps_timer).as_secs_f32();
            hud_text = format!(
                "FPS: {:.0} | XYZ: {:.1}, {:.1}, {:.1}",
                fps, player.position.x, player.position.y, player.position.z
            );
            frame_count = 0;
            fps_timer = now;
        }

        glfw.poll_events();

        let mut input = InputState::default();
        let mut pending_menu_action: Option<MenuAction> = None;

        for (_, event) in glfw::flush_messages(&events) {
            match event {
                WindowEvent::Focus(focused) => {
                    last_cursor = None;
                    if !focused
                        && game_state == GameState::Playing
                        && !inventory_open
                        && window.get_cursor_mode() == CursorMode::Disabled
                    {
                        window.set_cursor_mode(CursorMode::Normal);
                    }
                }
                WindowEvent::Char(ch) if game_state == GameState::MainMenu => {
                    seed_field_state.on_char_input(ch, &mut launch_config);
                }
                WindowEvent::Key(Key::Backspace, _, Action::Press | Action::Repeat, _)
                    if game_state == GameState::MainMenu =>
                {
                    seed_field_state.on_backspace(&mut launch_config);
                }
                WindowEvent::Key(Key::Enter, _, Action::Press, _)
                    if game_state == GameState::MainMenu && seed_field_state.is_focused =>
                {
                    pending_menu_action = Some(MenuAction::StartWorld);
                }
                WindowEvent::Key(Key::Escape, _, Action::Press, _) => {
                    if game_state == GameState::Playing && inventory_open {
                        inventory_open = false;
                        if let Some(cur) = inventory.cursor_stack.take() {
                            let rem = inventory.add_item(cur.item, cur.count);
                            if rem > 0 {
                                drop_world.spawn_drop(cur.item, rem, player.eye_position());
                            }
                        }
                        sync_cursor_mode(&mut window, game_state, inventory_open, &mut last_cursor);
                    } else if game_state.toggle_pause() {
                        sync_cursor_mode(&mut window, game_state, inventory_open, &mut last_cursor);
                    }
                }
                WindowEvent::Key(Key::E, _, Action::Press, _)
                    if game_state == GameState::Playing =>
                {
                    inventory_open = !inventory_open;
                    if !inventory_open {
                        // Se fechou o inventário segurando algo no cursor, devolve ao inventário
                        if let Some(cur) = inventory.cursor_stack.take() {
                            let rem = inventory.add_item(cur.item, cur.count);
                            if rem > 0 {
                                drop_world.spawn_drop(cur.item, rem, player.eye_position());
                            }
                        }
                    }
                    sync_cursor_mode(&mut window, game_state, inventory_open, &mut last_cursor);
                }
                WindowEvent::Key(key, _, Action::Press, _) if game_state == GameState::Playing => {
                    let slot = match key {
                        Key::Num1 => Some(0),
                        Key::Num2 => Some(1),
                        Key::Num3 => Some(2),
                        Key::Num4 => Some(3),
                        Key::Num5 => Some(4),
                        Key::Num6 => Some(5),
                        Key::Num7 => Some(6),
                        Key::Num8 => Some(7),
                        Key::Num9 => Some(8),
                        _ => None,
                    };
                    if let Some(s) = slot {
                        inventory.selected_hotbar = s;
                    }
                }
                WindowEvent::Scroll(_, yoffset)
                    if game_state == GameState::Playing && !inventory_open =>
                {
                    let delta = if yoffset > 0.0 { -1 } else { 1 };
                    inventory.selected_hotbar =
                        (inventory.selected_hotbar as isize + delta).rem_euclid(9) as usize;
                }
                WindowEvent::MouseButton(button, Action::Press, _) => {
                    if game_state == GameState::Playing {
                        if inventory_open {
                            let layout = InventoryLayout::compute(viewport_size.0, viewport_size.1);
                            if let Some(slot_idx) =
                                layout.slot_at(cursor_screen_pos.0, cursor_screen_pos.1)
                            {
                                match button {
                                    MouseButton::Button1 => {
                                        inventory.handle_slot_click(slot_idx, false)
                                    }
                                    MouseButton::Button2 => {
                                        inventory.handle_slot_click(slot_idx, true)
                                    }
                                    _ => {}
                                }
                            }
                        } else if window.get_cursor_mode() != CursorMode::Disabled {
                            sync_cursor_mode(
                                &mut window,
                                game_state,
                                inventory_open,
                                &mut last_cursor,
                            );
                        } else {
                            match button {
                                MouseButton::Button1 => input.primary_action = true,
                                MouseButton::Button2 => input.secondary_action = true,
                                _ => {}
                            }
                        }
                    } else if button == MouseButton::Button1 {
                        let (mx, my) = cursor_screen_pos;
                        pending_menu_action = match game_state {
                            GameState::MainMenu => {
                                let layout =
                                    MainMenuLayout::compute(viewport_size.0, viewport_size.1);
                                layout.handle_click(mx, my, &mut seed_field_state)
                            }
                            GameState::Paused => {
                                let layout =
                                    PauseMenuLayout::compute(viewport_size.0, viewport_size.1);
                                layout.handle_click(mx, my)
                            }
                            GameState::GameOver => {
                                let layout =
                                    GameOverLayout::compute(viewport_size.0, viewport_size.1);
                                layout.handle_click(mx, my)
                            }
                            GameState::Playing => None,
                        };
                    }
                }
                WindowEvent::FramebufferSize(w, h) if h > 0 => {
                    viewport_size = (w as f32, h as f32);
                    unsafe {
                        gl.viewport(0, 0, w, h);
                    }
                }
                WindowEvent::CursorPos(xpos, ypos) => {
                    cursor_screen_pos = (xpos as f32, ypos as f32);
                    if game_state == GameState::Playing
                        && !inventory_open
                        && window.get_cursor_mode() == CursorMode::Disabled
                    {
                        if let Some((lx, ly)) = last_cursor {
                            let dx = (xpos - lx) as f32;
                            let dy = (ypos - ly) as f32;
                            if dx.abs() < 350.0 && dy.abs() < 350.0 {
                                input.mouse_delta_x += dx;
                                input.mouse_delta_y += dy;
                            }
                        }
                        last_cursor = Some((xpos, ypos));
                    }
                }
                _ => {}
            }
        }

        // Executa ações disparadas pelos menus de UI (MainMenu, Paused, GameOver)
        if let Some(action) = pending_menu_action {
            match action {
                MenuAction::RandomizeSeed => {
                    launch_config.randomize_seed();
                    unsafe {
                        let (new_player, new_spawn, new_inv, new_drops, new_entities, new_events) =
                            initialize_world_session(
                                &gl,
                                &mut renderer,
                                &mut world,
                                launch_config.seed,
                            );
                        player = new_player;
                        spawn_pos = new_spawn;
                        inventory = new_inv;
                        drop_world = new_drops;
                        entity_world = new_entities;
                        game_events = new_events;
                    }
                    panoramic_time = 0.0;
                }
                MenuAction::StartWorld => {
                    unsafe {
                        let (new_player, new_spawn, new_inv, new_drops, new_entities, new_events) =
                            initialize_world_session(
                                &gl,
                                &mut renderer,
                                &mut world,
                                launch_config.seed,
                            );
                        player = new_player;
                        spawn_pos = new_spawn;
                        inventory = new_inv;
                        drop_world = new_drops;
                        entity_world = new_entities;
                        game_events = new_events;
                    }
                    inventory_open = false;
                    damage_flash = 0.0;
                    game_state.start_world();
                    sync_cursor_mode(&mut window, game_state, inventory_open, &mut last_cursor);
                }
                MenuAction::ResumeGame => {
                    if game_state.toggle_pause() {
                        sync_cursor_mode(&mut window, game_state, inventory_open, &mut last_cursor);
                    }
                }
                MenuAction::RespawnPlayer => {
                    if game_state.respawn() {
                        player.respawn(spawn_pos, &mut inventory);
                        drop_world = DropWorld::new();
                        game_events = EventBus::new();
                        inventory_open = false;
                        damage_flash = 0.0;
                        sync_cursor_mode(&mut window, game_state, inventory_open, &mut last_cursor);
                    }
                }
                MenuAction::QuitToMenu => {
                    if game_state.return_to_main_menu() {
                        inventory_open = false;
                        damage_flash = 0.0;
                        panoramic_time = 0.0;
                        seed_field_state.is_focused = true;

                        // Limpa drops, inventário e recarrega panorama limpo na GPU
                        unsafe {
                            let (
                                new_player,
                                new_spawn,
                                new_inv,
                                new_drops,
                                new_entities,
                                new_events,
                            ) = initialize_world_session(
                                &gl,
                                &mut renderer,
                                &mut world,
                                launch_config.seed,
                            );
                            player = new_player;
                            spawn_pos = new_spawn;
                            inventory = new_inv;
                            drop_world = new_drops;
                            entity_world = new_entities;
                            game_events = new_events;
                        }

                        sync_cursor_mode(&mut window, game_state, inventory_open, &mut last_cursor);
                    }
                }
                MenuAction::ExitApp => {
                    window.set_should_close(true);
                }
            }
        }

        // Atualiza animações passivas de UI/Menu conforme o estado
        if game_state == GameState::MainMenu {
            seed_field_state.update(dt);
            panoramic_time += dt;
        }

        // Simulação de gameplay executa estritamente quando game_state == GameState::Playing
        let mut selected_block = None;

        if game_state.should_simulate_gameplay() {
            damage_flash = (damage_flash - dt * 2.5).max(0.0);

            // Leitura contínua do teclado e botão direito segurado
            if !inventory_open {
                if window.get_key(Key::W) == Action::Press {
                    input.forward += 1.0;
                }
                if window.get_key(Key::S) == Action::Press {
                    input.forward -= 1.0;
                }
                if window.get_key(Key::D) == Action::Press {
                    input.right += 1.0;
                }
                if window.get_key(Key::A) == Action::Press {
                    input.right -= 1.0;
                }
                input.jump = window.get_key(Key::Space) == Action::Press;
                input.sneak = window.get_key(Key::LeftShift) == Action::Press;
                input.sprint = window.get_key(Key::LeftControl) == Action::Press;
                input.secondary_held =
                    window.get_mouse_button(MouseButton::Button2) == Action::Press;
            }

            // Carrega/descarrega chunks infinitos ao redor do jogador e atualiza malhas
            let (_, unloaded) = world.update_around(player.position);
            for coord in unloaded {
                unsafe {
                    renderer.remove_chunk_mesh(&gl, coord);
                }
            }
            for coord in world.take_dirty_chunks() {
                if let Some(chunk) = world.get_chunk(coord) {
                    let mesh = build_chunk_mesh(chunk, &world, &renderer.atlas);
                    unsafe {
                        renderer.upload_chunk_mesh(&gl, coord, &mesh);
                    }
                }
            }

            player.update(dt, &input, &world, &mut inventory, &mut game_events);
            entity_world.update(dt, &mut player, &world, &mut drop_world, &mut game_events);

            // Processa eventos do domínio (Observer / Event-driven)
            for ev in game_events.drain() {
                match ev {
                    GameEvent::PlayerDamaged { .. } => {
                        damage_flash = 1.0;
                    }
                    GameEvent::PlayerDied { .. } => {
                        inventory_open = false;
                        if game_state.on_player_died() {
                            sync_cursor_mode(
                                &mut window,
                                game_state,
                                inventory_open,
                                &mut last_cursor,
                            );
                        }
                    }
                    _ => {}
                }
            }

            // Atualiza física e atração magnética dos drops apenas se ainda estiver vivo/jogando
            if game_state == GameState::Playing {
                let player_center = player.position + Vec3::new(0.0, 0.9, 0.0);
                drop_world.update(dt, player_center, &mut inventory, &world);

                let (block_hit, ray_target) = if !inventory_open {
                    raycast_target(
                        player.eye_position(),
                        player.look_direction(),
                        6.0, // Alcance para blocos
                        3.8, // Alcance corpo a corpo para entidades
                        &world,
                        &entity_world.entities,
                    )
                } else {
                    (None, None)
                };

                selected_block = block_hit.map(|h| h.block_pos);

                if input.primary_action {
                    match ray_target {
                        Some(RayTarget::Entity(ent_hit)) => {
                            let weapon_damage = inventory.held_attack_damage();
                            entity_world.damage_entity(
                                ent_hit.entity_id,
                                weapon_damage,
                                player.position,
                            );
                        }
                        Some(RayTarget::Block(hit)) => {
                            let broken =
                                world.get_block(hit.block_pos.x, hit.block_pos.y, hit.block_pos.z);
                            if broken.is_breakable() {
                                world.set_block(
                                    hit.block_pos.x,
                                    hit.block_pos.y,
                                    hit.block_pos.z,
                                    BlockId::Air,
                                );
                                let center = hit.block_pos.as_vec3() + Vec3::splat(0.5);
                                if let Some(drop_block) = broken.drop_block() {
                                    drop_world.spawn_drop(ItemId::Block(drop_block), 1, center);
                                }
                                if broken == BlockId::Leaves
                                    && ((hit.block_pos.x.wrapping_mul(31)
                                        ^ hit.block_pos.z.wrapping_mul(17))
                                        & 7
                                        == 0)
                                {
                                    drop_world.spawn_drop(ItemId::Food(FoodType::Apple), 1, center);
                                }
                            }
                        }
                        None => {}
                    }
                } else if input.secondary_action {
                    if let Some(hit) = block_hit {
                        if let Some(selected_stack) = inventory.selected_stack() {
                            if selected_stack.item.category() == ItemCategory::Block {
                                if let Some(block_to_place) = selected_stack.item.as_block() {
                                    let target = hit.block_pos + hit.face_normal;
                                    let block_aabb = Aabb {
                                        min: target.as_vec3(),
                                        max: target.as_vec3() + Vec3::ONE,
                                    };
                                    let player_aabb = player.current_aabb();
                                    let overlaps_player = player_aabb.min.x < block_aabb.max.x
                                        && player_aabb.max.x > block_aabb.min.x
                                        && player_aabb.min.y < block_aabb.max.y
                                        && player_aabb.max.y > block_aabb.min.y
                                        && player_aabb.min.z < block_aabb.max.z
                                        && player_aabb.max.z > block_aabb.min.z;

                                    if !overlaps_player
                                        && world.set_block(
                                            target.x,
                                            target.y,
                                            target.z,
                                            block_to_place,
                                        )
                                    {
                                        inventory.consume_selected_one();
                                    }
                                }
                            }
                        }
                    }
                }
            }
        }

        // Seleciona câmera orbital panorâmica no MainMenu ou câmera em 1ª pessoa nos demais estados
        let aspect_ratio = viewport_size.0 / viewport_size.1.max(1.0);
        let mvp = if game_state.is_panoramic_camera() {
            GlRenderer::panoramic_mvp(
                spawn_pos,
                panoramic_time,
                aspect_ratio,
                70.0_f32.to_radians(),
            )
        } else {
            let target_fov = if player.is_sprinting && game_state == GameState::Playing {
                78.0_f32
            } else {
                70.0_f32
            };
            let proj = Mat4::perspective_rh_gl(target_fov.to_radians(), aspect_ratio, 0.1, 250.0);
            proj * player.view_matrix()
        };

        let ui_context = UiRenderContext {
            game_state,
            inventory: &inventory,
            inventory_open,
            cursor_pos: cursor_screen_pos,
            hud_debug_text: &hud_text,
            health: player.health.current,
            hunger: player.hunger,
            eat_progress: player.eat_progress(),
            damage_flash,
            launch_config: &launch_config,
            seed_field_state: &seed_field_state,
        };

        unsafe {
            renderer.render(
                &gl,
                mvp,
                selected_block,
                viewport_size,
                &drop_world.drops,
                &entity_world.entities,
                &ui_context,
            );
        }

        window.swap_buffers();
    }
}
