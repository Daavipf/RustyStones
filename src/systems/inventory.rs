use glfw::{CursorMode, Key, MouseButton};

use crate::components::{Player, Transform};
use crate::ecs::World;
use crate::items::{CraftingMode, ItemStack, PlayerInventory, RecipeCatalog, HOTBAR_SIZE};
use crate::math::Vec3;
use crate::platform::{InputState, PlatformWindow};
use crate::render::{compute_ui_layout, UiRenderer, UiSlotTarget};
use crate::systems::drops::spawn_drop_entity;

pub fn init_ui_renderer_system(world: &mut World) {
    world.insert_resource(UiRenderer::new());
}

pub fn inventory_system(world: &mut World) {
    let Some(player_entity) = world
        .get_storage::<Player>()
        .and_then(|s| s.iter().next().map(|(e, _)| e))
    else {
        return;
    };

    let (
        e_pressed,
        esc_pressed,
        left_click,
        right_click,
        scroll_y,
        cursor_pos,
        screen_size,
        num_keys,
    ) = {
        let input = world.resource::<InputState>();
        let nums = [
            input.is_key_just_pressed(Key::Num1),
            input.is_key_just_pressed(Key::Num2),
            input.is_key_just_pressed(Key::Num3),
            input.is_key_just_pressed(Key::Num4),
            input.is_key_just_pressed(Key::Num5),
            input.is_key_just_pressed(Key::Num6),
            input.is_key_just_pressed(Key::Num7),
            input.is_key_just_pressed(Key::Num8),
            input.is_key_just_pressed(Key::Num9),
        ];
        (
            input.is_key_just_pressed(Key::E),
            input.is_key_just_pressed(Key::Escape),
            input.is_mouse_just_pressed(MouseButton::Button1),
            input.is_mouse_just_pressed(MouseButton::Button2),
            input.scroll_delta.1,
            input.cursor_pos,
            input.framebuffer_size,
            nums,
        )
    };

    let mut overflow_drops: Vec<ItemStack> = Vec::new();
    let new_mode: CraftingMode;

    {
        let mut inv = world
            .get_storage_mut::<PlayerInventory>()
            .unwrap()
            .get_mut(player_entity)
            .unwrap()
            .clone();

        // 1. Seleção de hotbar via teclas 1..9 e scroll do mouse
        for (idx, pressed) in num_keys.iter().enumerate() {
            if *pressed {
                inv.selected_hotbar = idx;
            }
        }
        if scroll_y.abs() > 0.01 {
            let step = if scroll_y > 0.0 { HOTBAR_SIZE - 1 } else { 1 };
            inv.selected_hotbar = (inv.selected_hotbar + step) % HOTBAR_SIZE;
        }

        // 2. Alternância de abertura/fechamento do inventário
        if e_pressed {
            if inv.mode.is_open() {
                overflow_drops.extend(inv.close_and_return_items());
            } else {
                inv.mode = CraftingMode::Inventory2x2;
            }
        } else if esc_pressed && inv.mode.is_open() {
            overflow_drops.extend(inv.close_and_return_items());
        }

        // 3. Processa cliques nos slots quando a interface está aberta
        if inv.mode.is_open() && (left_click || right_click) {
            let layout = compute_ui_layout(screen_size.0 as f32, screen_size.1 as f32, inv.mode);
            if let Some(hit_slot) = layout
                .slots
                .iter()
                .find(|r| r.contains(cursor_pos.0, cursor_pos.1))
            {
                match hit_slot.target {
                    UiSlotTarget::Inventory(idx) => {
                        if left_click {
                            PlayerInventory::left_click_slot(&mut inv.cursor, &mut inv.slots[idx]);
                        } else {
                            PlayerInventory::right_click_slot(&mut inv.cursor, &mut inv.slots[idx]);
                        }
                    }
                    UiSlotTarget::CraftGrid(idx) => {
                        if left_click {
                            PlayerInventory::left_click_slot(
                                &mut inv.cursor,
                                &mut inv.craft_grid[idx],
                            );
                        } else {
                            PlayerInventory::right_click_slot(
                                &mut inv.cursor,
                                &mut inv.craft_grid[idx],
                            );
                        }
                    }
                    UiSlotTarget::CraftOutput => {
                        if left_click || right_click {
                            take_craft_output(&mut inv);
                        }
                    }
                }
            }
        }

        // 4. Recalcula a saída da receita a partir da grade atual
        if inv.mode.is_open() {
            let dim = inv.mode.grid_dim();
            inv.craft_output = world
                .resource::<RecipeCatalog>()
                .match_grid(&inv.craft_grid, dim);
        } else {
            inv.craft_output = None;
        }

        new_mode = inv.mode;
        *world
            .get_storage_mut::<PlayerInventory>()
            .unwrap()
            .get_mut(player_entity)
            .unwrap() = inv;
    }

    // 5. Sincroniza modo do cursor GLFW (Disabled em jogo, Normal na UI)
    {
        let desired_cursor = if new_mode.is_open() {
            CursorMode::Normal
        } else {
            CursorMode::Disabled
        };
        let platform = world.resource_mut::<PlatformWindow>();
        if platform.window.get_cursor_mode() != desired_cursor {
            platform.window.set_cursor_mode(desired_cursor);
            world.resource_mut::<InputState>().last_cursor = None;
        }
    }

    // 6. Dropa itens excedentes ao fechar inventário
    if !overflow_drops.is_empty() {
        let drop_origin = world
            .get_storage::<Transform>()
            .and_then(|s| s.get(player_entity))
            .map(|t| t.position.add(Vec3::new(0.0, 1.1, 0.0)))
            .unwrap_or(Vec3::new(8.0, 24.0, 8.0));

        for stack in overflow_drops {
            spawn_drop_entity(world, drop_origin, stack.item, stack.count);
        }
    }
}

fn take_craft_output(inv: &mut PlayerInventory) {
    let Some(output) = inv.craft_output else {
        return;
    };

    let can_take = match inv.cursor {
        None => true,
        Some(c) => c.item == output.item && c.count + output.count <= c.item.def().max_stack,
    };

    if !can_take {
        return;
    }

    // Consome 1 unidade de cada slot ocupado na grade de crafting
    for slot in &mut inv.craft_grid {
        if let Some(st) = slot {
            if st.count > 1 {
                st.count -= 1;
            } else {
                *slot = None;
            }
        }
    }

    match &mut inv.cursor {
        None => inv.cursor = Some(output),
        Some(c) => c.count += output.count,
    }
}
