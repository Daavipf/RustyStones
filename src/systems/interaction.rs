use glfw::{Key, MouseButton};

use crate::components::{
    Collider, Health, Hunger, Mob, MobAi, Player, PlayerCamera, RiggedPose, Transform, Velocity,
};
use crate::ecs::{Entity, World};
use crate::items::{CraftingMode, ItemId, PlayerInventory};
use crate::math::Vec3;
use crate::platform::{InputState, Time};
use crate::render::OverlayRenderer;
use crate::systems::drops::spawn_drop_entity;
use crate::systems::game_state::GameState;
use crate::voxel::{raycast_voxel, BlockId, RaycastHit, VoxelWorld};

const MAX_REACH: f32 = 5.5;
const MELEE_REACH: f32 = 3.8;
const PLACE_COOLDOWN: f32 = 0.20;

#[derive(Default)]
pub struct BlockInteraction {
    pub target: Option<RaycastHit>,
    pub break_progress: f32,
    pub place_timer: f32,
}

pub fn init_overlay_system(world: &mut World) {
    world.insert_resource(OverlayRenderer::new());
}

pub fn block_interaction_system(world: &mut World) {
    if !world.resource::<GameState>().is_playing() {
        let interaction = world.resource_mut::<BlockInteraction>();
        interaction.break_progress = 0.0;
        interaction.target = None;
        return;
    }

    let dt = world.resource::<Time>().delta;

    let Some(player_entity) = world
        .get_storage::<Player>()
        .and_then(|s| s.iter().next().map(|(e, _)| e))
    else {
        return;
    };

    let ui_open = world
        .get_storage::<PlayerInventory>()
        .and_then(|s| s.get(player_entity))
        .is_some_and(|inv| inv.mode.is_open());

    if ui_open {
        world.resource_mut::<BlockInteraction>().break_progress = 0.0;
        return;
    }

    let (left_down, left_just_pressed, right_down, right_just_pressed, sneak_down) = {
        let input = world.resource::<InputState>();
        (
            input.is_mouse_down(MouseButton::Button1),
            input.is_mouse_just_pressed(MouseButton::Button1),
            input.is_mouse_down(MouseButton::Button2),
            input.is_mouse_just_pressed(MouseButton::Button2),
            input.is_key_down(Key::LeftShift),
        )
    };

    {
        let interaction = world.resource_mut::<BlockInteraction>();
        interaction.place_timer = (interaction.place_timer - dt).max(0.0);
    }

    let (player_pos, yaw, pitch, col, eye_height) = {
        let t = world
            .get_storage::<Transform>()
            .unwrap()
            .get(player_entity)
            .unwrap();
        let c = world
            .get_storage::<Collider>()
            .unwrap()
            .get(player_entity)
            .unwrap();
        let cam = world
            .get_storage::<PlayerCamera>()
            .unwrap()
            .get(player_entity)
            .unwrap();
        (t.position, t.yaw, t.pitch, *c, cam.current_eye_height)
    };

    let eye = Vec3::new(player_pos.x, player_pos.y + eye_height, player_pos.z);
    let forward = world
        .get_storage::<PlayerCamera>()
        .unwrap()
        .get(player_entity)
        .unwrap()
        .forward(yaw, pitch);

    // 0. Combate corpo a corpo contra mobs na linha de visão ao clicar com botão esquerdo
    if left_just_pressed {
        if let Some(pose) = world
            .get_storage_mut::<RiggedPose>()
            .and_then(|s| s.get_mut(player_entity))
        {
            pose.swing_progress = 1.0;
        }

        if let Some(mob_target) = raycast_mob(world, eye, forward, MELEE_REACH) {
            let dmg = held_attack_damage(world, player_entity);
            let damaged = world
                .get_storage_mut::<Health>()
                .and_then(|s| s.get_mut(mob_target))
                .is_some_and(|h| h.apply_damage(dmg));

            if damaged {
                let horiz = Vec3::new(forward.x, 0.0, forward.z).normalize();
                if let Some(vel) = world
                    .get_storage_mut::<Velocity>()
                    .and_then(|s| s.get_mut(mob_target))
                {
                    vel.linear.x += horiz.x * 5.5;
                    vel.linear.y = 4.0;
                    vel.linear.z += horiz.z * 5.5;
                }
                if let Some(ai) = world
                    .get_storage_mut::<MobAi>()
                    .and_then(|s| s.get_mut(mob_target))
                {
                    ai.panic_timer = 3.5;
                    ai.wander_dir = horiz;
                }
            }
            world.resource_mut::<BlockInteraction>().break_progress = 0.0;
            return;
        }
    }

    // 1. Consumo de comida na mão ao clicar com botão direito
    if right_just_pressed {
        let held_food = world
            .get_storage::<PlayerInventory>()
            .and_then(|s| s.get(player_entity))
            .and_then(|inv| inv.held_stack())
            .and_then(|st| st.item.def().food);

        if let Some((nutrition, sat)) = held_food {
            let can_eat = world
                .get_storage::<Hunger>()
                .and_then(|s| s.get(player_entity))
                .is_some_and(|h| h.can_eat());

            if can_eat {
                if let Some(h) = world
                    .get_storage_mut::<Hunger>()
                    .and_then(|s| s.get_mut(player_entity))
                {
                    h.eat(nutrition, sat);
                }
                if let Some(inv) = world
                    .get_storage_mut::<PlayerInventory>()
                    .and_then(|s| s.get_mut(player_entity))
                {
                    inv.consume_held_one();
                }
                world.resource_mut::<BlockInteraction>().place_timer = PLACE_COOLDOWN;
                return;
            }
        }
    }

    let hit = {
        let vw = world.resource::<VoxelWorld>();
        raycast_voxel(vw, eye, forward, MAX_REACH)
    };

    let prev_target = world.resource::<BlockInteraction>().target;
    if hit.map(|h| h.block_pos) != prev_target.map(|h| h.block_pos) {
        world.resource_mut::<BlockInteraction>().break_progress = 0.0;
    }
    world.resource_mut::<BlockInteraction>().target = hit;

    let Some(hit) = hit else {
        world.resource_mut::<BlockInteraction>().break_progress = 0.0;
        return;
    };

    // 2. Quebra progressiva baseada na dureza do material e spawn de DropItem
    if left_down {
        let def = hit.block.def();
        let speed_mult = held_mining_multiplier(world, player_entity);
        let completed = if def.hardness <= 0.0 {
            true
        } else {
            let speed = speed_mult / def.hardness;
            let interaction = world.resource_mut::<BlockInteraction>();
            interaction.break_progress += speed * dt;
            interaction.break_progress >= 1.0
        };

        if completed {
            let removed = world.resource_mut::<VoxelWorld>().set_block(
                hit.block_pos[0],
                hit.block_pos[1],
                hit.block_pos[2],
                BlockId::Air,
            );
            if removed {
                if let Some(drop_item) = def.drop.and_then(ItemId::from_block) {
                    let center = Vec3::new(
                        hit.block_pos[0] as f32 + 0.5,
                        hit.block_pos[1] as f32 + 0.5,
                        hit.block_pos[2] as f32 + 0.5,
                    );
                    spawn_drop_entity(world, center, drop_item, 1);
                }
            }
            let interaction = world.resource_mut::<BlockInteraction>();
            interaction.break_progress = 0.0;
            interaction.target = None;
            return;
        }
    } else {
        world.resource_mut::<BlockInteraction>().break_progress = 0.0;
    }

    // 3. Interação com bloco interativo (ex: Crafting Table) ao clicar com botão direito sem Shift
    if right_just_pressed && !sneak_down && hit.block.def().interactable {
        if hit.block == BlockId::CraftingTable {
            if let Some(inv_storage) = world.get_storage_mut::<PlayerInventory>() {
                if let Some(inv) = inv_storage.get_mut(player_entity) {
                    inv.mode = CraftingMode::CraftingTable3x3;
                }
            }
            world.resource_mut::<BlockInteraction>().place_timer = PLACE_COOLDOWN;
            return;
        }
    }

    // 4. Colocação de bloco a partir do slot ativo da hotbar do jogador
    let can_place = right_just_pressed
        || (right_down && world.resource::<BlockInteraction>().place_timer <= 0.0);

    if can_place && hit.normal != [0, 0, 0] {
        let block_to_place = world
            .get_storage::<PlayerInventory>()
            .and_then(|s| s.get(player_entity))
            .and_then(|inv| inv.held_stack())
            .and_then(|st| st.item.def().place_block);

        if let Some(to_place) = block_to_place {
            let px = hit.block_pos[0] + hit.normal[0];
            let py = hit.block_pos[1] + hit.normal[1];
            let pz = hit.block_pos[2] + hit.normal[2];

            let target_current = world.resource::<VoxelWorld>().get_block(px, py, pz);
            if !target_current.is_solid() && !intersects_player_aabb(player_pos, &col, px, py, pz) {
                if world
                    .resource_mut::<VoxelWorld>()
                    .set_block(px, py, pz, to_place)
                {
                    if let Some(inv_storage) = world.get_storage_mut::<PlayerInventory>() {
                        if let Some(inv) = inv_storage.get_mut(player_entity) {
                            inv.consume_held_one();
                        }
                    }
                    world.resource_mut::<BlockInteraction>().place_timer = PLACE_COOLDOWN;
                }
            }
        }
    }
}

fn raycast_mob(world: &World, origin: Vec3, dir: Vec3, max_dist: f32) -> Option<Entity> {
    let mobs = world.get_storage::<Mob>()?;
    let transforms = world.get_storage::<Transform>()?;
    let colliders = world.get_storage::<Collider>()?;

    let mut best_entity = None;
    let mut best_t = max_dist;

    for (entity, _) in mobs.iter() {
        let (Some(t), Some(c)) = (transforms.get(entity), colliders.get(entity)) else {
            continue;
        };
        let min = Vec3::new(
            t.position.x - c.half_extents.x,
            t.position.y,
            t.position.z - c.half_extents.z,
        );
        let max = Vec3::new(
            t.position.x + c.half_extents.x,
            t.position.y + c.half_extents.y * 2.0,
            t.position.z + c.half_extents.z,
        );
        if let Some(hit_t) = intersect_ray_aabb(origin, dir, min, max) {
            if hit_t <= best_t {
                best_t = hit_t;
                best_entity = Some(entity);
            }
        }
    }

    best_entity
}

fn intersect_ray_aabb(origin: Vec3, dir: Vec3, min: Vec3, max: Vec3) -> Option<f32> {
    let inv_x = if dir.x.abs() > 1e-6 {
        1.0 / dir.x
    } else {
        f32::INFINITY
    };
    let inv_y = if dir.y.abs() > 1e-6 {
        1.0 / dir.y
    } else {
        f32::INFINITY
    };
    let inv_z = if dir.z.abs() > 1e-6 {
        1.0 / dir.z
    } else {
        f32::INFINITY
    };

    let t1 = (min.x - origin.x) * inv_x;
    let t2 = (max.x - origin.x) * inv_x;
    let t3 = (min.y - origin.y) * inv_y;
    let t4 = (max.y - origin.y) * inv_y;
    let t5 = (min.z - origin.z) * inv_z;
    let t6 = (max.z - origin.z) * inv_z;

    let tmin = t1.min(t2).max(t3.min(t4)).max(t5.min(t6));
    let tmax = t1.max(t2).min(t3.max(t4)).min(t5.max(t6));

    if tmax >= 0.0 && tmin <= tmax {
        Some(tmin.max(0.0))
    } else {
        None
    }
}

fn held_attack_damage(world: &World, player_entity: u32) -> f32 {
    let held = world
        .get_storage::<PlayerInventory>()
        .and_then(|s| s.get(player_entity))
        .and_then(|inv| inv.held_stack())
        .map(|st| st.item);

    match held {
        Some(ItemId::WoodenPickaxe) => 3.0,
        Some(ItemId::StonePickaxe) => 4.5,
        _ => 2.0,
    }
}

fn held_mining_multiplier(world: &World, player_entity: u32) -> f32 {
    let held = world
        .get_storage::<PlayerInventory>()
        .and_then(|s| s.get(player_entity))
        .and_then(|inv| inv.held_stack())
        .map(|st| st.item);

    match held {
        Some(ItemId::WoodenPickaxe) => 2.0,
        Some(ItemId::StonePickaxe) => 3.5,
        _ => 1.0,
    }
}

#[inline]
fn intersects_player_aabb(player_pos: Vec3, col: &Collider, bx: i32, by: i32, bz: i32) -> bool {
    let p_min_x = player_pos.x - col.half_extents.x;
    let p_max_x = player_pos.x + col.half_extents.x;
    let p_min_y = player_pos.y;
    let p_max_y = player_pos.y + col.half_extents.y * 2.0;
    let p_min_z = player_pos.z - col.half_extents.z;
    let p_max_z = player_pos.z + col.half_extents.z;

    let b_min_x = bx as f32;
    let b_max_x = b_min_x + 1.0;
    let b_min_y = by as f32;
    let b_max_y = b_min_y + 1.0;
    let b_min_z = bz as f32;
    let b_max_z = b_min_z + 1.0;

    p_min_x < b_max_x
        && p_max_x > b_min_x
        && p_min_y < b_max_y
        && p_max_y > b_min_y
        && p_min_z < b_max_z
        && p_max_z > b_min_z
}
