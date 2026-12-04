mod application;
mod domain;
mod infrastructure;

use std::time::Instant;

use glam::{Mat4, Vec3};
use glfw::{Action, Context, CursorMode, Key, MouseButton, WindowEvent, WindowHint};
use glow::HasContext;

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
use infrastructure::renderer::{GlRenderer, InventoryLayout};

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
    window.set_cursor_pos_polling(true);
    window.set_framebuffer_size_polling(true);
    window.set_mouse_button_polling(true);
    window.set_scroll_polling(true);
    window.set_focus_polling(true);
    window.set_cursor_mode(CursorMode::Disabled);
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

    let generator = ProceduralWorldGenerator::new(20261204);
    let spawn_y = generator.surface_height_at(0, 0);
    let generator = ProceduralWorldGenerator::new(20261204);
    let pig_y = generator.surface_height_at(4, 4);
    let sheep_y = generator.surface_height_at(-6, 3);
    let zombie_y = generator.surface_height_at(10, -8);
    let mut world = WorldService::new(generator, 6);
    let mut player = Player::new(Vec3::new(0.5, spawn_y, 0.5));

    // Pré-carrega os chunks ao redor do spawn antes da física iniciar
    world.preload_around(player.position, 4);
    for coord in world.take_dirty_chunks() {
        if let Some(chunk) = world.get_chunk(coord) {
            let mesh = build_chunk_mesh(chunk, &world, &renderer.atlas);
            unsafe {
                renderer.upload_chunk_mesh(&gl, coord, &mesh);
            }
        }
    }

    let mut hud_text = format!("FPS: 60 | XYZ: 0.5, {:.1}, 0.5", spawn_y);
    let mut last_frame = Instant::now();
    let mut fps_timer = Instant::now();
    let mut frame_count = 0u32;
    let mut last_cursor: Option<(f64, f64)> = None;
    let mut viewport_size = (1280.0_f32, 720.0_f32);

    let mut inventory = Inventory::new();
    let mut drop_world = DropWorld::new();
    let mut entity_world = EntityWorld::new(20261204);
    entity_world.spawn(MobKind::Pig, Vec3::new(4.5, pig_y, 4.5));
    entity_world.spawn(MobKind::Sheep, Vec3::new(-5.5, sheep_y, 3.5));
    entity_world.spawn(MobKind::Zombie, Vec3::new(10.5, zombie_y, -8.5));
    let mut inventory_open = false;
    let mut cursor_screen_pos = (640.0_f32, 360.0_f32);
    let mut game_events = EventBus::new();
    let mut damage_flash = 0.0_f32;
    let spawn_pos = Vec3::new(0.5, spawn_y, 0.5);

    // Itens iniciais de comida para testar o ciclo de fome e regeneração
    inventory.add_item(ItemId::Food(FoodType::Apple), 4);
    inventory.add_item(ItemId::Food(FoodType::CookedBeef), 4);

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

        for (_, event) in glfw::flush_messages(&events) {
            match event {
                WindowEvent::Focus(focused) => {
                    last_cursor = None;
                    if !focused
                        && !inventory_open
                        && window.get_cursor_mode() == CursorMode::Disabled
                    {
                        window.set_cursor_mode(CursorMode::Normal);
                    }
                }
                WindowEvent::Key(Key::E, _, Action::Press, _) => {
                    inventory_open = !inventory_open;
                    last_cursor = None;
                    if inventory_open {
                        window.set_cursor_mode(CursorMode::Normal);
                    } else {
                        // Se fechou o inventário segurando algo no cursor, devolve ao inventário
                        if let Some(cur) = inventory.cursor_stack.take() {
                            let rem = inventory.add_item(cur.item, cur.count);
                            if rem > 0 {
                                drop_world.spawn_drop(cur.item, rem, player.eye_position());
                            }
                        }
                        window.set_cursor_mode(CursorMode::Disabled);
                    }
                }
                WindowEvent::Key(Key::Escape, _, Action::Press, _) => {
                    if inventory_open {
                        inventory_open = false;
                        last_cursor = None;
                        if let Some(cur) = inventory.cursor_stack.take() {
                            let rem = inventory.add_item(cur.item, cur.count);
                            if rem > 0 {
                                drop_world.spawn_drop(cur.item, rem, player.eye_position());
                            }
                        }
                        window.set_cursor_mode(CursorMode::Disabled);
                    } else {
                        window.set_should_close(true);
                    }
                }
                WindowEvent::Key(key, _, Action::Press, _) => {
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
                WindowEvent::Scroll(_, yoffset) if !inventory_open => {
                    let delta = if yoffset > 0.0 { -1 } else { 1 };
                    inventory.selected_hotbar =
                        (inventory.selected_hotbar as isize + delta).rem_euclid(9) as usize;
                }
                WindowEvent::MouseButton(button, Action::Press, _) => {
                    if inventory_open {
                        let layout = InventoryLayout::compute(viewport_size.0, viewport_size.1);
                        if let Some(slot_idx) =
                            layout.slot_at(cursor_screen_pos.0, cursor_screen_pos.1)
                        {
                            match button {
                                MouseButton::Button1 => {
                                    inventory.handle_slot_click(slot_idx, false)
                                }
                                MouseButton::Button2 => inventory.handle_slot_click(slot_idx, true),
                                _ => {}
                            }
                        }
                    } else if window.get_cursor_mode() != CursorMode::Disabled {
                        window.set_cursor_mode(CursorMode::Disabled);
                        last_cursor = None;
                    } else {
                        match button {
                            MouseButton::Button1 => input.primary_action = true,
                            MouseButton::Button2 => input.secondary_action = true,
                            _ => {}
                        }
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
                    if !inventory_open && window.get_cursor_mode() == CursorMode::Disabled {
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
            input.secondary_held = window.get_mouse_button(MouseButton::Button2) == Action::Press;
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
                    player.respawn(spawn_pos);
                    damage_flash = 1.0;
                }
                _ => {}
            }
        }

        // Atualiza física e atração magnética dos drops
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

        if input.primary_action {
            match ray_target {
                Some(RayTarget::Entity(ent_hit)) => {
                    let weapon_damage = inventory.held_attack_damage();
                    entity_world.damage_entity(ent_hit.entity_id, weapon_damage, player.position);
                }
                Some(RayTarget::Block(hit)) => {
                    let broken = world.get_block(hit.block_pos.x, hit.block_pos.y, hit.block_pos.z);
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
                                && world.set_block(target.x, target.y, target.z, block_to_place)
                            {
                                inventory.consume_selected_one();
                            }
                        }
                    }
                }
            }
        }

        // FOV dinâmico sutil ao correr (como no Minecraft)
        let target_fov = if player.is_sprinting {
            78.0_f32
        } else {
            70.0_f32
        };
        let aspect_ratio = viewport_size.0 / viewport_size.1;
        let proj = Mat4::perspective_rh_gl(target_fov.to_radians(), aspect_ratio, 0.1, 250.0);
        let mvp = proj * player.view_matrix();

        unsafe {
            renderer.render(
                &gl,
                mvp,
                block_hit.map(|h| h.block_pos),
                viewport_size,
                &inventory,
                inventory_open,
                cursor_screen_pos,
                &drop_world.drops,
                &entity_world.entities,
                &hud_text,
                player.health.current,
                player.hunger,
                player.eat_progress(),
                damage_flash,
            );
        }

        window.swap_buffers();
    }
}
