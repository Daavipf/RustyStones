use glfw::Key;

use crate::components::{
    CameraPerspective, Collider, FallTracker, Health, Hunger, Player, PlayerCamera, RiggedPose,
    Transform, Velocity,
};
use crate::ecs::{Entity, World};
use crate::items::PlayerInventory;
use crate::math::Vec3;
use crate::platform::{InputState, Time};
use crate::render::PlayerMesh;
use crate::systems::game_state::{GameMode, GameState};
use crate::voxel::{VoxelWorld, CHUNK_HEIGHT};

const EPSILON: f32 = 0.001;
const EDGE_DROP_LIMIT: f32 = 0.6;

pub fn spawn_player_system(world: &mut World) {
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

    let player_entity = world.spawn();
    world.insert_component(
        player_entity,
        Transform {
            position: Vec3::new(spawn_x, spawn_y, spawn_z),
            yaw: -90.0,
            pitch: 0.0,
        },
    );
    world.insert_component(player_entity, Velocity::default());
    world.insert_component(
        player_entity,
        Collider {
            half_extents: Vec3::new(0.3, 0.9, 0.3),
            standing_height: 1.8,
            sneaking_height: 1.5,
            on_ground: false,
            sneaking: false,
        },
    );
    world.insert_component(
        player_entity,
        Player {
            walk_speed: 4.317,
            sprint_speed: 5.612,
            sneak_speed: 1.3,
            jump_velocity: 8.5,
            gravity: 28.0,
        },
    );
    world.insert_component(
        player_entity,
        PlayerCamera {
            perspective: CameraPerspective::FirstPerson,
            current_distance: 0.0,
            target_distance: 0.0,
            eye_offset_standing: 1.62,
            eye_offset_sneaking: 1.27,
            current_eye_height: 1.62,
            sensitivity: 0.12,
            fov_deg: 70.0,
            computed_eye: Vec3::new(spawn_x, spawn_y + 1.62, spawn_z),
            computed_target: Vec3::new(spawn_x, spawn_y + 1.62, spawn_z - 1.0),
        },
    );
    world.insert_component(player_entity, PlayerMesh::build(0.3, 1.8));
    world.insert_component(player_entity, PlayerInventory::default());
    world.insert_component(player_entity, Health::new(20.0));
    world.insert_component(player_entity, Hunger::default());
    world.insert_component(player_entity, FallTracker::default());
    world.insert_component(player_entity, RiggedPose::default());
}

pub fn player_movement_system(world: &mut World) {
    if !world.resource::<GameState>().is_playing() {
        return;
    }

    let dt = world.resource::<Time>().delta;
    let (dx, dy, f_in, b_in, l_in, r_in, jump_in, sprint_in, sneak_in, f5_pressed) = {
        let input = world.resource::<InputState>();
        (
            input.mouse_delta.0,
            input.mouse_delta.1,
            input.is_key_down(Key::W),
            input.is_key_down(Key::S),
            input.is_key_down(Key::A),
            input.is_key_down(Key::D),
            input.is_key_down(Key::Space),
            input.is_key_down(Key::LeftControl),
            input.is_key_down(Key::LeftShift),
            input.is_key_just_pressed(Key::F5),
        )
    };

    let player_entities: Vec<Entity> = world
        .get_storage::<Player>()
        .map(|s| s.iter().map(|(e, _)| e).collect())
        .unwrap_or_default();

    for entity in player_entities {
        let ui_open = world
            .get_storage::<PlayerInventory>()
            .and_then(|s| s.get(entity))
            .is_some_and(|inv| inv.mode.is_open());

        let can_sprint = world
            .get_storage::<Hunger>()
            .and_then(|s| s.get(entity))
            .is_none_or(|h| h.food > 6.0);

        let player = *world.get_storage::<Player>().unwrap().get(entity).unwrap();
        let sens = world
            .get_storage::<PlayerCamera>()
            .unwrap()
            .get(entity)
            .unwrap()
            .sensitivity;

        let (yaw, pos) = {
            let t = world
                .get_storage_mut::<Transform>()
                .unwrap()
                .get_mut(entity)
                .unwrap();
            if !ui_open {
                t.yaw += dx * sens;
                t.pitch = (t.pitch - dy * sens).clamp(-89.9, 89.9);
            }
            (t.yaw, t.position)
        };

        let mut col = *world
            .get_storage::<Collider>()
            .unwrap()
            .get(entity)
            .unwrap();
        if !ui_open && sneak_in {
            col.sneaking = true;
            col.half_extents.y = col.sneaking_height * 0.5;
        } else if col.sneaking && can_stand_up(world.resource::<VoxelWorld>(), pos, &col) {
            col.sneaking = false;
            col.half_extents.y = col.standing_height * 0.5;
        }
        *world
            .get_storage_mut::<Collider>()
            .unwrap()
            .get_mut(entity)
            .unwrap() = col;

        let on_ground = col.on_ground;
        let is_sneaking = col.sneaking;

        let yaw_rad = yaw.to_radians();
        let forward = Vec3::new(yaw_rad.cos(), 0.0, yaw_rad.sin()).normalize();
        let right = Vec3::new(-forward.z, 0.0, forward.x);

        let mut wish = Vec3::default();
        if !ui_open {
            if f_in {
                wish = wish.add(forward);
            }
            if b_in {
                wish = wish.sub(forward);
            }
            if r_in {
                wish = wish.add(right);
            }
            if l_in {
                wish = wish.sub(right);
            }
        }
        let wish_dir = wish.normalize();

        let speed = if is_sneaking {
            player.sneak_speed
        } else if sprint_in && f_in && can_sprint {
            player.sprint_speed
        } else {
            player.walk_speed
        };

        {
            let vel = world
                .get_storage_mut::<Velocity>()
                .unwrap()
                .get_mut(entity)
                .unwrap();
            vel.linear.x = wish_dir.x * speed;
            vel.linear.z = wish_dir.z * speed;

            if !ui_open && jump_in && on_ground {
                vel.linear.y = player.jump_velocity;
            } else {
                vel.linear.y -= player.gravity * dt;
            }
        }

        if f5_pressed && !ui_open {
            let cam = world
                .get_storage_mut::<PlayerCamera>()
                .unwrap()
                .get_mut(entity)
                .unwrap();
            cam.perspective = cam.perspective.next();
            cam.target_distance = match cam.perspective {
                CameraPerspective::FirstPerson => 0.0,
                CameraPerspective::ThirdPersonBack | CameraPerspective::ThirdPersonFront => 4.0,
            };
        }
    }
}

pub fn player_physics_system(world: &mut World) {
    if !world.resource::<GameState>().is_playing() {
        return;
    }

    let dt = world.resource::<Time>().delta;
    let player_entities: Vec<Entity> = world
        .get_storage::<Player>()
        .map(|s| s.iter().map(|(e, _)| e).collect())
        .unwrap_or_default();

    for entity in player_entities {
        let mut pos = world
            .get_storage::<Transform>()
            .unwrap()
            .get(entity)
            .unwrap()
            .position;
        let mut vel = world
            .get_storage::<Velocity>()
            .unwrap()
            .get(entity)
            .unwrap()
            .linear;
        let mut col = *world
            .get_storage::<Collider>()
            .unwrap()
            .get(entity)
            .unwrap();

        {
            let vw = world.resource::<VoxelWorld>();

            if col.sneaking && col.on_ground {
                let step_x = vel.x * dt;
                if step_x.abs() > 0.0
                    && !has_ground_support(vw, Vec3::new(pos.x + step_x, pos.y, pos.z), &col)
                {
                    vel.x = 0.0;
                }
                let step_z = vel.z * dt;
                if step_z.abs() > 0.0
                    && !has_ground_support(vw, Vec3::new(pos.x, pos.y, pos.z + step_z), &col)
                {
                    vel.z = 0.0;
                }
            }

            step_entity_physics(vw, &mut pos, &mut vel, &mut col, dt);
        }

        world
            .get_storage_mut::<Transform>()
            .unwrap()
            .get_mut(entity)
            .unwrap()
            .position = pos;
        world
            .get_storage_mut::<Velocity>()
            .unwrap()
            .get_mut(entity)
            .unwrap()
            .linear = vel;
        *world
            .get_storage_mut::<Collider>()
            .unwrap()
            .get_mut(entity)
            .unwrap() = col;
    }
}

/// Integração e resolução AABB por eixo (Y -> X -> Z) compartilhada entre jogador e mobs.
pub fn step_entity_physics(
    vw: &VoxelWorld,
    pos: &mut Vec3,
    vel: &mut Vec3,
    col: &mut Collider,
    dt: f32,
) {
    pos.y += vel.y * dt;
    col.on_ground = false;
    if collides_world(vw, *pos, col) {
        if vel.y < 0.0 {
            pos.y = pos.y.floor() + 1.0;
            while collides_world(vw, *pos, col) {
                pos.y += 0.01;
            }
            col.on_ground = true;
        } else if vel.y > 0.0 {
            let top = pos.y + col.half_extents.y * 2.0;
            pos.y = top.floor() - col.half_extents.y * 2.0 - EPSILON;
        }
        vel.y = 0.0;
    }

    pos.x += vel.x * dt;
    if collides_world(vw, *pos, col) {
        if vel.x > 0.0 {
            let max_x = pos.x + col.half_extents.x;
            pos.x = max_x.floor() - col.half_extents.x - EPSILON;
        } else if vel.x < 0.0 {
            let min_x = pos.x - col.half_extents.x;
            pos.x = min_x.floor() + 1.0 + col.half_extents.x + EPSILON;
        }
        vel.x = 0.0;
    }

    pos.z += vel.z * dt;
    if collides_world(vw, *pos, col) {
        if vel.z > 0.0 {
            let max_z = pos.z + col.half_extents.z;
            pos.z = max_z.floor() - col.half_extents.z - EPSILON;
        } else if vel.z < 0.0 {
            let min_z = pos.z - col.half_extents.z;
            pos.z = min_z.floor() + 1.0 + col.half_extents.z + EPSILON;
        }
        vel.z = 0.0;
    }
}

pub fn update_player_camera_system(world: &mut World) {
    let dt = world.resource::<Time>().delta;
    let mode = world.resource::<GameState>().mode;

    // Câmera panorâmica orbital suave durante o Menu Inicial
    if mode == GameMode::MainMenu {
        world.resource_mut::<GameState>().menu_pan_angle += dt * 0.14;
        let angle = world.resource::<GameState>().menu_pan_angle;
        let center = Vec3::new(8.0, 22.0, 8.0);
        let radius = 34.0;
        let eye = Vec3::new(
            center.x + angle.cos() * radius,
            38.0 + (angle * 0.5).sin() * 3.0,
            center.z + angle.sin() * radius,
        );

        if let Some(cam_storage) = world.get_storage_mut::<PlayerCamera>() {
            for (_, cam) in cam_storage.iter_mut() {
                cam.computed_eye = eye;
                cam.computed_target = center;
            }
        }
        return;
    }

    let lerp_factor = (18.0 * dt).min(1.0);

    let player_entities: Vec<Entity> = world
        .get_storage::<PlayerCamera>()
        .map(|s| s.iter().map(|(e, _)| e).collect())
        .unwrap_or_default();

    for entity in player_entities {
        let transform = *world
            .get_storage::<Transform>()
            .unwrap()
            .get(entity)
            .unwrap();
        let sneaking = world
            .get_storage::<Collider>()
            .unwrap()
            .get(entity)
            .unwrap()
            .sneaking;

        let mut cam = *world
            .get_storage::<PlayerCamera>()
            .unwrap()
            .get(entity)
            .unwrap();

        let target_eye_h = if sneaking {
            cam.eye_offset_sneaking
        } else {
            cam.eye_offset_standing
        };
        cam.current_eye_height += (target_eye_h - cam.current_eye_height) * lerp_factor;
        cam.current_distance += (cam.target_distance - cam.current_distance) * lerp_factor;

        let pivot = Vec3::new(
            transform.position.x,
            transform.position.y + cam.current_eye_height,
            transform.position.z,
        );
        let look_dir = cam.forward(transform.yaw, transform.pitch);

        match cam.perspective {
            CameraPerspective::FirstPerson => {
                cam.computed_eye = pivot;
                cam.computed_target = pivot.add(look_dir);
            }
            CameraPerspective::ThirdPersonBack => {
                let arm_dir = look_dir.scale(-1.0);
                let safe_dist = {
                    let vw = world.resource::<VoxelWorld>();
                    clip_camera_ray(vw, pivot, arm_dir, cam.current_distance)
                };
                cam.computed_eye = pivot.add(arm_dir.scale(safe_dist));
                cam.computed_target = pivot;
            }
            CameraPerspective::ThirdPersonFront => {
                let arm_dir = look_dir;
                let safe_dist = {
                    let vw = world.resource::<VoxelWorld>();
                    clip_camera_ray(vw, pivot, arm_dir, cam.current_distance)
                };
                cam.computed_eye = pivot.add(arm_dir.scale(safe_dist));
                cam.computed_target = pivot;
            }
        }

        *world
            .get_storage_mut::<PlayerCamera>()
            .unwrap()
            .get_mut(entity)
            .unwrap() = cam;
    }
}

pub fn collides_world(vw: &VoxelWorld, pos: Vec3, col: &Collider) -> bool {
    let min_x = (pos.x - col.half_extents.x).floor() as i32;
    let max_x = (pos.x + col.half_extents.x - EPSILON).floor() as i32;
    let min_y = pos.y.floor() as i32;
    let max_y = (pos.y + col.half_extents.y * 2.0 - EPSILON).floor() as i32;
    let min_z = (pos.z - col.half_extents.z).floor() as i32;
    let max_z = (pos.z + col.half_extents.z - EPSILON).floor() as i32;

    for y in min_y..=max_y {
        for z in min_z..=max_z {
            for x in min_x..=max_x {
                if vw.get_block(x, y, z).is_solid() {
                    return true;
                }
            }
        }
    }
    false
}

fn can_stand_up(vw: &VoxelWorld, pos: Vec3, col: &Collider) -> bool {
    let mut standing_col = *col;
    standing_col.half_extents.y = col.standing_height * 0.5;
    !collides_world(vw, pos, &standing_col)
}

fn has_ground_support(vw: &VoxelWorld, pos: Vec3, col: &Collider) -> bool {
    let mut probe_pos = pos;
    probe_pos.y -= EDGE_DROP_LIMIT;
    collides_world(vw, probe_pos, col)
}

fn clip_camera_ray(vw: &VoxelWorld, origin: Vec3, dir: Vec3, max_dist: f32) -> f32 {
    let step = 0.05;
    let margin = 0.25;
    let mut d = 0.0;
    while d <= max_dist {
        let p = origin.add(dir.scale(d));
        let bx = p.x.floor() as i32;
        let by = p.y.floor() as i32;
        let bz = p.z.floor() as i32;
        if vw.get_block(bx, by, bz).is_solid() {
            return (d - margin).max(0.1);
        }
        d += step;
    }
    max_dist
}
