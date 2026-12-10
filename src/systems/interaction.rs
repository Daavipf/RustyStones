use glfw::{Key, MouseButton};

use crate::components::{Collider, Player, PlayerCamera, Transform};
use crate::ecs::World;
use crate::math::Vec3;
use crate::platform::{InputState, Time};
use crate::render::OverlayRenderer;
use crate::voxel::{raycast_voxel, BlockId, RaycastHit, VoxelWorld};

const MAX_REACH: f32 = 5.5;
const PLACE_COOLDOWN: f32 = 0.20;

pub struct BlockInteraction {
    pub target: Option<RaycastHit>,
    pub break_progress: f32,
    pub place_timer: f32,
    pub selected_block: BlockId,
}

impl Default for BlockInteraction {
    fn default() -> Self {
        Self {
            target: None,
            break_progress: 0.0,
            place_timer: 0.0,
            selected_block: BlockId::Cobblestone,
        }
    }
}

pub fn init_overlay_system(world: &mut World) {
    world.insert_resource(OverlayRenderer::new());
}

pub fn block_interaction_system(world: &mut World) {
    let dt = world.resource::<Time>().delta;

    let (left_down, right_down, right_just_pressed, sel_1, sel_2, sel_3, sel_4) = {
        let input = world.resource::<InputState>();
        (
            input.is_mouse_down(MouseButton::Button1),
            input.is_mouse_down(MouseButton::Button2),
            input.is_mouse_just_pressed(MouseButton::Button2),
            input.is_key_just_pressed(Key::Num1),
            input.is_key_just_pressed(Key::Num2),
            input.is_key_just_pressed(Key::Num3),
            input.is_key_just_pressed(Key::Num4),
        )
    };

    {
        let interaction = world.resource_mut::<BlockInteraction>();
        if sel_1 {
            interaction.selected_block = BlockId::Cobblestone;
        } else if sel_2 {
            interaction.selected_block = BlockId::Wood;
        } else if sel_3 {
            interaction.selected_block = BlockId::Dirt;
        } else if sel_4 {
            interaction.selected_block = BlockId::Glass;
        }
        interaction.place_timer = (interaction.place_timer - dt).max(0.0);
    }

    // Obtém dados espaciais do jogador ativo
    let Some(player_entity) = world
        .get_storage::<Player>()
        .and_then(|s| s.iter().next().map(|(e, _)| e))
    else {
        return;
    };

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

    // 1. Quebra progressiva baseada na dureza do material
    if left_down {
        let hardness = hit.block.def().hardness;
        if hardness <= 0.0 {
            world.resource_mut::<VoxelWorld>().set_block(
                hit.block_pos[0],
                hit.block_pos[1],
                hit.block_pos[2],
                BlockId::Air,
            );
            world.resource_mut::<BlockInteraction>().break_progress = 0.0;
        } else {
            let speed = 1.0 / hardness;
            let progress = {
                let interaction = world.resource_mut::<BlockInteraction>();
                interaction.break_progress += speed * dt;
                interaction.break_progress
            };

            if progress >= 1.0 {
                world.resource_mut::<VoxelWorld>().set_block(
                    hit.block_pos[0],
                    hit.block_pos[1],
                    hit.block_pos[2],
                    BlockId::Air,
                );
                let interaction = world.resource_mut::<BlockInteraction>();
                interaction.break_progress = 0.0;
                interaction.target = None;
            }
        }
    } else {
        world.resource_mut::<BlockInteraction>().break_progress = 0.0;
    }

    // 2. Colocação de bloco respeitando AABB do jogador
    let can_place = right_just_pressed
        || (right_down && world.resource::<BlockInteraction>().place_timer <= 0.0);

    if can_place && hit.normal != [0, 0, 0] {
        let px = hit.block_pos[0] + hit.normal[0];
        let py = hit.block_pos[1] + hit.normal[1];
        let pz = hit.block_pos[2] + hit.normal[2];

        let target_current = world.resource::<VoxelWorld>().get_block(px, py, pz);
        if !target_current.is_solid() && !intersects_player_aabb(player_pos, &col, px, py, pz) {
            let to_place = world.resource::<BlockInteraction>().selected_block;
            if world
                .resource_mut::<VoxelWorld>()
                .set_block(px, py, pz, to_place)
            {
                world.resource_mut::<BlockInteraction>().place_timer = PLACE_COOLDOWN;
            }
        }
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
