// src/systems/mobs.rs
use glam::{IVec3, Vec3};

use crate::components::mobs::{MobKind, MobState};
use crate::components::{Collider, Health, MobBrain, NavPath, Transform, Velocity, WalkAnimation};
use crate::domain::block::BlockId;
use crate::domain::events::EventBus;
use crate::domain::health::DamageSource;
use crate::domain::inventory::{FoodType, ItemId};
use crate::domain::pathfinding::{find_voxel_path, is_walkable_stand};
use crate::domain::physics::Aabb;
use crate::domain::player::Player;
use crate::domain::ports::WorldAccess;
use crate::domain::world_time::WorldTime;
use crate::ecs::{spawn_drop_entity, spawn_mob_entity, DespawnQueue, MobSpawnerState, World};

const PATH_RECALC_INTERVAL: f32 = 0.25;
const ASTAR_MAX_NODES: usize = 64;
const MOB_GRAVITY: f32 = 28.0;
const MOB_JUMP_VELOCITY: f32 = 8.4;

/// Aplica dano a um mob no ECS, aplicando knockback e mudando estado para Flee/Chase.
pub fn damage_mob_ecs(ecs: &mut World, entity_index: u32, amount: f32, attacker_pos: Vec3) -> bool {
    let Some(health) = ecs
        .storage_mut::<Health>()
        .and_then(|s| s.get_mut(entity_index))
    else {
        return false;
    };
    if health.invuln_timer > 0.0 || health.is_dead() {
        return false;
    }
    health.current = (health.current - amount).max(0.0);
    health.invuln_timer = 0.45;

    let pos = ecs
        .storage::<Transform>()
        .and_then(|s| s.get(entity_index))
        .map(|t| t.position)
        .unwrap_or(Vec3::ZERO);

    let mut away = Vec3::new(pos.x - attacker_pos.x, 0.0, pos.z - attacker_pos.z);
    away = if away.length_squared() > 1e-4 {
        away.normalize()
    } else {
        Vec3::X
    };

    let on_ground = ecs
        .storage::<Collider>()
        .and_then(|s| s.get(entity_index))
        .map(|c| c.on_ground)
        .unwrap_or(false);

    if let Some(vel) = ecs
        .storage_mut::<Velocity>()
        .and_then(|s| s.get_mut(entity_index))
    {
        vel.0.x = away.x * 5.2;
        vel.0.z = away.z * 5.2;
        if on_ground {
            vel.0.y = 4.2;
        }
    }
    if on_ground {
        if let Some(col) = ecs
            .storage_mut::<Collider>()
            .and_then(|s| s.get_mut(entity_index))
        {
            col.on_ground = false;
        }
    }

    if let Some(brain) = ecs
        .storage_mut::<MobBrain>()
        .and_then(|s| s.get_mut(entity_index))
    {
        if !brain.kind.is_hostile() {
            brain.state = MobState::Flee {
                away_dir: away,
                timer: 4.0,
            };
            if let Some(nav) = ecs
                .storage_mut::<NavPath>()
                .and_then(|s| s.get_mut(entity_index))
            {
                nav.clear();
            }
        } else {
            brain.state = MobState::Chase;
        }
    }

    true
}

/// Atualiza IA, navegação A*, física AABB, combate corpo a corpo, spawn natural e loot de mobs.
pub fn step_mobs_ecs(
    ecs: &mut World,
    dt: f32,
    player: &mut Player,
    voxel_world: &impl WorldAccess,
    world_time: &WorldTime,
    events: &mut EventBus,
) {
    let p_pos = player.position;
    let mut despawns = DespawnQueue::default();

    let active_mobs: Vec<u32> = match ecs.storage::<MobBrain>() {
        Some(s) => s.iter().map(|(idx, _)| idx).collect(),
        None => Vec::new(),
    };

    // 1. Despawn por distância (> 72 blocos) ou morte prévia
    let mut alive_count = 0usize;
    for &idx in &active_mobs {
        let is_dead = ecs
            .storage::<Health>()
            .and_then(|s| s.get(idx))
            .map(|h| h.is_dead())
            .unwrap_or(true);
        let dist_sq = ecs
            .storage::<Transform>()
            .and_then(|s| s.get(idx))
            .map(|t| t.position.distance_squared(p_pos))
            .unwrap_or(f32::MAX);

        if is_dead || dist_sq >= 72.0 * 72.0 {
            if let Some(eid) = ecs.entity_at_index(idx) {
                despawns.push(eid);
            }
        } else {
            alive_count += 1;
        }
    }
    despawns.flush(ecs);

    // 2. Spawn natural periódico até 18 mobs ativos
    let mut spawn_req: Option<(MobKind, Vec3, u64)> = None;
    if let Some(spawner) = ecs.resource_mut::<MobSpawnerState>() {
        spawner.spawn_timer -= dt;
        if spawner.spawn_timer <= 0.0 {
            spawner.spawn_timer = 4.0;
            if alive_count < 18 {
                if let Some((kind, pos)) =
                    compute_natural_spawn(&mut spawner.seed, p_pos, voxel_world, world_time)
                {
                    spawn_req = Some((kind, pos, spawner.seed));
                }
            }
        }
    }
    if let Some((kind, pos, seed)) = spawn_req {
        spawn_mob_entity(ecs, kind, pos, seed);
    }

    // 3. Simulação de cada mob ativo (IA -> Física -> Combate -> Loot)
    let current_mobs: Vec<u32> = match ecs.storage::<MobBrain>() {
        Some(s) => s.iter().map(|(idx, _)| idx).collect(),
        None => return,
    };

    let mut pending_drops: Vec<(ItemId, u8, Vec3)> = Vec::new();

    for idx in current_mobs {
        if let Some(h) = ecs.storage_mut::<Health>().and_then(|s| s.get_mut(idx)) {
            if h.invuln_timer > 0.0 {
                h.invuln_timer = (h.invuln_timer - dt).max(0.0);
            }
        }

        let pos = ecs
            .storage::<Transform>()
            .and_then(|s| s.get(idx))
            .unwrap()
            .position;
        let to_player = p_pos - pos;
        let dist_to_player = to_player.length();

        // 3a. IA e Caminho A*
        let (wish_dir, speed_mult, kind, can_attack) = step_mob_ai_single(
            ecs,
            idx,
            dt,
            pos,
            p_pos,
            dist_to_player,
            voxel_world,
            world_time,
        );

        // 3b. Física AABB + Auto-jump em degraus de 1 bloco
        step_mob_physics_single(ecs, idx, dt, wish_dir, speed_mult, kind, voxel_world);

        // 3c. Ataque corpo a corpo
        if can_attack && kind.is_hostile() && dist_to_player < 1.35 {
            if player.apply_damage(3.0, DamageSource::EntityAttack, events) {
                if let Some(b) = ecs.storage_mut::<MobBrain>().and_then(|s| s.get_mut(idx)) {
                    b.attack_cooldown = 1.0;
                }
                let mut kb = Vec3::new(to_player.x, 0.0, to_player.z);
                if kb.length_squared() > 1e-4 {
                    kb = kb.normalize();
                    player.velocity.x += kb.x * 4.5;
                    player.velocity.z += kb.z * 4.5;
                }
            }
        }

        // 3d. Morte e agendamento de loot
        let dead_now = ecs
            .storage::<Health>()
            .and_then(|s| s.get(idx))
            .map(|h| h.is_dead())
            .unwrap_or(false);
        if dead_now {
            let drop_pos = pos + Vec3::new(0.0, 0.5, 0.0);
            let loot = match kind {
                MobKind::Pig => (ItemId::Food(FoodType::CookedBeef), 1),
                MobKind::Sheep => (ItemId::Block(BlockId::Sand), 1),
                MobKind::Zombie => (ItemId::Food(FoodType::Apple), 1),
            };
            pending_drops.push((loot.0, loot.1, drop_pos));
            if let Some(eid) = ecs.entity_at_index(idx) {
                despawns.push(eid);
            }
        }
    }

    despawns.flush(ecs);

    for (item, count, drop_pos) in pending_drops {
        let counter = if let Some(spawner) = ecs.resource_mut::<MobSpawnerState>() {
            spawner.drop_counter = spawner.drop_counter.wrapping_add(1);
            spawner.drop_counter
        } else {
            1
        };
        spawn_drop_entity(ecs, item, count, drop_pos, counter);
    }
}

fn step_mob_ai_single(
    ecs: &mut World,
    idx: u32,
    dt: f32,
    pos: Vec3,
    player_pos: Vec3,
    dist_to_player: f32,
    world: &impl WorldAccess,
    world_time: &WorldTime,
) -> (Vec3, f32, MobKind, bool) {
    let mut brain = *ecs.storage::<MobBrain>().and_then(|s| s.get(idx)).unwrap();
    let mut nav = *ecs.storage::<NavPath>().and_then(|s| s.get(idx)).unwrap();

    if brain.attack_cooldown > 0.0 {
        brain.attack_cooldown = (brain.attack_cooldown - dt).max(0.0);
    }

    if brain.kind.is_hostile() {
        let local_sky = world.get_sky_light(
            pos.x.floor() as i32,
            (pos.y + 1.0).floor() as i32,
            pos.z.floor() as i32,
        );
        let effective_light =
            ((local_sky as f32) * (world_time.sky_light_level() as f32 / 15.0)).round() as u8;
        let aggro_range = if effective_light <= 7 { 16.0 } else { 4.5 };

        if dist_to_player <= aggro_range {
            brain.state = MobState::Chase;
        } else if dist_to_player > aggro_range + 6.0
            && !matches!(brain.state, MobState::Idle { .. })
        {
            brain.state = MobState::Idle { timer: 2.0 };
            nav.clear();
        }
    } else {
        match brain.state {
            MobState::Idle { mut timer } => {
                timer -= dt;
                if timer <= 0.0 {
                    let angle = brain.next_rand_f32() * std::f32::consts::TAU;
                    let radius = 3.0 + brain.next_rand_f32() * 5.0;
                    let tx = (pos.x + angle.cos() * radius).floor() as i32;
                    let tz = (pos.z + angle.sin() * radius).floor() as i32;

                    let mut found_target = None;
                    for dy in -3..=3 {
                        let cand = IVec3::new(tx, pos.y.floor() as i32 + dy, tz);
                        if is_walkable_stand(cand, world) {
                            found_target = Some(Vec3::new(
                                cand.x as f32 + 0.5,
                                cand.y as f32,
                                cand.z as f32 + 0.5,
                            ));
                            break;
                        }
                    }

                    if let Some(target) = found_target {
                        let wander_time = 3.0 + brain.next_rand_f32() * 2.0;
                        brain.state = MobState::Wander {
                            target,
                            timer: wander_time,
                        };
                        nav.recalc_timer = 0.0;
                    } else {
                        brain.state = MobState::Idle {
                            timer: 2.0 + brain.next_rand_f32() * 2.0,
                        };
                    }
                } else {
                    brain.state = MobState::Idle { timer };
                }
            }
            MobState::Wander { target, mut timer } => {
                timer -= dt;
                let horiz_dist = Vec3::new(target.x - pos.x, 0.0, target.z - pos.z).length();
                if timer <= 0.0 || horiz_dist < 0.6 {
                    brain.state = MobState::Idle {
                        timer: 3.0 + brain.next_rand_f32() * 2.0,
                    };
                    nav.clear();
                } else {
                    brain.state = MobState::Wander { target, timer };
                }
            }
            MobState::Flee {
                away_dir,
                mut timer,
            } => {
                timer -= dt;
                if timer <= 0.0 {
                    brain.state = MobState::Idle { timer: 2.0 };
                } else {
                    brain.state = MobState::Flee { away_dir, timer };
                }
            }
            MobState::Chase => {}
        }
    }

    let (wish_dir, speed_mult) = match brain.state {
        MobState::Idle { .. } => (Vec3::ZERO, 0.0),
        MobState::Flee { away_dir, .. } => (away_dir, 1.55),
        MobState::Wander { target, .. } => {
            update_nav_path(&mut nav, dt, pos, target, world);
            (compute_steering(&mut nav, pos, target), 0.75)
        }
        MobState::Chase => {
            update_nav_path(&mut nav, dt, pos, player_pos, world);
            (compute_steering(&mut nav, pos, player_pos), 1.0)
        }
    };

    let can_attack = brain.attack_cooldown <= 0.0;
    let kind = brain.kind;

    if let Some(b) = ecs.storage_mut::<MobBrain>().and_then(|s| s.get_mut(idx)) {
        *b = brain;
    }
    if let Some(n) = ecs.storage_mut::<NavPath>().and_then(|s| s.get_mut(idx)) {
        *n = nav;
    }

    (wish_dir, speed_mult, kind, can_attack)
}

fn update_nav_path(nav: &mut NavPath, dt: f32, pos: Vec3, target: Vec3, world: &impl WorldAccess) {
    nav.recalc_timer -= dt;
    if nav.recalc_timer <= 0.0 {
        nav.recalc_timer = PATH_RECALC_INTERVAL;
        let start = IVec3::new(
            pos.x.floor() as i32,
            (pos.y + 0.1).floor() as i32,
            pos.z.floor() as i32,
        );
        let goal = IVec3::new(
            target.x.floor() as i32,
            (target.y + 0.1).floor() as i32,
            target.z.floor() as i32,
        );
        let nodes = find_voxel_path(start, goal, ASTAR_MAX_NODES, world);
        nav.set_from_slice(&nodes);
    }
}

fn compute_steering(nav: &mut NavPath, pos: Vec3, fallback_target: Vec3) -> Vec3 {
    while let Some(next_node) = nav.current() {
        let wp = Vec3::new(
            next_node.x as f32 + 0.5,
            next_node.y as f32,
            next_node.z as f32 + 0.5,
        );
        let d = Vec3::new(wp.x - pos.x, 0.0, wp.z - pos.z).length();
        if d < 0.45 {
            nav.advance();
        } else {
            break;
        }
    }

    let target_pt = if let Some(next_node) = nav.current() {
        Vec3::new(
            next_node.x as f32 + 0.5,
            next_node.y as f32,
            next_node.z as f32 + 0.5,
        )
    } else {
        fallback_target
    };

    let mut dir = Vec3::new(target_pt.x - pos.x, 0.0, target_pt.z - pos.z);
    if dir.length_squared() > 1e-4 {
        dir = dir.normalize();
    }
    dir
}

fn step_mob_physics_single(
    ecs: &mut World,
    idx: u32,
    dt: f32,
    wish_dir: Vec3,
    speed_mult: f32,
    kind: MobKind,
    world: &impl WorldAccess,
) {
    let mut transform = *ecs.storage::<Transform>().and_then(|s| s.get(idx)).unwrap();
    let mut vel = ecs
        .storage::<Velocity>()
        .and_then(|s| s.get(idx))
        .unwrap()
        .0;
    let mut col = *ecs.storage::<Collider>().and_then(|s| s.get(idx)).unwrap();

    let target_speed = kind.walk_speed() * speed_mult;
    let accel = if col.on_ground { 24.0 } else { 8.0 };
    vel.x += (wish_dir.x * target_speed - vel.x) * (accel * dt).min(1.0);
    vel.z += (wish_dir.z * target_speed - vel.z) * (accel * dt).min(1.0);

    if wish_dir.length_squared() > 0.01 {
        transform.yaw = wish_dir.z.atan2(wish_dir.x);
    }

    vel.y -= MOB_GRAVITY * dt;
    let (w, h) = (col.width, col.height);

    let dy = vel.y * dt;
    transform.position.y += dy;
    if Aabb::from_feet(transform.position, w, h).intersects_world(world) {
        transform.position.y -= dy;
        if dy < 0.0 {
            col.on_ground = true;
        }
        vel.y = 0.0;
    } else if dy.abs() > 1e-4 {
        col.on_ground = false;
    }

    let dx = vel.x * dt;
    let dz = vel.z * dt;
    let mut hit_horizontal_wall = false;

    transform.position.x += dx;
    if Aabb::from_feet(transform.position, w, h).intersects_world(world) {
        transform.position.x -= dx;
        vel.x = 0.0;
        hit_horizontal_wall = true;
    }

    transform.position.z += dz;
    if Aabb::from_feet(transform.position, w, h).intersects_world(world) {
        transform.position.z -= dz;
        vel.z = 0.0;
        hit_horizontal_wall = true;
    }

    if hit_horizontal_wall && col.on_ground && wish_dir.length_squared() > 0.05 {
        let probe_pos = transform.position + Vec3::new(wish_dir.x * 0.45, 1.05, wish_dir.z * 0.45);
        if !Aabb::from_feet(probe_pos, w, h).intersects_world(world) {
            vel.y = MOB_JUMP_VELOCITY;
            col.on_ground = false;
        }
    }

    if let Some(t) = ecs.storage_mut::<Transform>().and_then(|s| s.get_mut(idx)) {
        *t = transform;
    }
    if let Some(v) = ecs.storage_mut::<Velocity>().and_then(|s| s.get_mut(idx)) {
        v.0 = vel;
    }
    if let Some(c) = ecs.storage_mut::<Collider>().and_then(|s| s.get_mut(idx)) {
        *c = col;
    }

    let horiz_speed = Vec3::new(vel.x, 0.0, vel.z).length();
    if let Some(anim) = ecs
        .storage_mut::<WalkAnimation>()
        .and_then(|s| s.get_mut(idx))
    {
        if horiz_speed > 0.15 {
            anim.phase += horiz_speed * dt * 4.5;
        } else {
            anim.phase = 0.0;
        }
    }
}

fn compute_natural_spawn(
    seed: &mut u64,
    center: Vec3,
    world: &impl WorldAccess,
    world_time: &WorldTime,
) -> Option<(MobKind, Vec3)> {
    *seed = seed
        .wrapping_mul(6364136223846793005)
        .wrapping_add(1442695040888963407);
    let angle = ((*seed >> 40) as f32 / (1u64 << 24) as f32) * std::f32::consts::TAU;
    let dist = 16.0 + ((*seed >> 24) & 0xF) as f32;

    let sx = (center.x + angle.cos() * dist).floor() as i32;
    let sz = (center.z + angle.sin() * dist).floor() as i32;
    let base_y = center.y.floor() as i32;
    let global_sky = world_time.sky_light_level() as f32 / 15.0;

    for dy in (-12..=12).rev() {
        let feet = IVec3::new(sx, base_y + dy, sz);
        if !is_walkable_stand(feet, world) {
            continue;
        }
        let local_sky = world.get_sky_light(feet.x, feet.y, feet.z);
        let effective_light = ((local_sky as f32) * global_sky).round() as u8;
        let ground_block = world.get_block(feet.x, feet.y - 1, feet.z);

        let chosen_kind = if effective_light <= 7 {
            Some(MobKind::Zombie)
        } else if effective_light >= 9 && ground_block == BlockId::Grass {
            if ((*seed >> 16) & 1) == 0 {
                Some(MobKind::Pig)
            } else {
                Some(MobKind::Sheep)
            }
        } else {
            None
        };

        if let Some(kind) = chosen_kind {
            return Some((
                kind,
                Vec3::new(sx as f32 + 0.5, feet.y as f32, sz as f32 + 0.5),
            ));
        }
    }
    None
}
