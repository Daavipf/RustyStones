use std::cmp::Ordering;
use std::collections::{BinaryHeap, HashMap};

use crate::components::{
    Collider, Combat, Health, Mob, MobAi, MobKind, Player, RiggedPose, Transform, Velocity,
};
use crate::ecs::{Entity, World};
use crate::items::ItemId;
use crate::math::Vec3;
use crate::platform::Time;
use crate::render::WorldTime;
use crate::systems::drops::spawn_drop_entity;
use crate::systems::game_state::GameState;
use crate::systems::player::{collides_world, step_entity_physics};
use crate::voxel::{VoxelWorld, CHUNK_HEIGHT};

const PATH_RECOMPUTE_INTERVAL: f32 = 0.65;
const AGGRO_RANGE: f32 = 16.0;
const DEAGGRO_RANGE: f32 = 24.0;
const MAX_ASTAR_NODES: usize = 320;

/// Spawna um grupo inicial de mobs passivos (Pig, Sheep) e hostis (Zombie) no terreno.
pub fn spawn_initial_mobs_system(world: &mut World) {
    let spawns: [(MobKind, f32, f32); 6] = [
        (MobKind::Pig, 14.0, 12.0),
        (MobKind::Pig, 18.0, 6.0),
        (MobKind::Sheep, 4.0, 15.0),
        (MobKind::Sheep, 11.0, 18.0),
        (MobKind::Zombie, 24.0, 20.0),
        (MobKind::Zombie, -8.0, 16.0),
    ];

    for (kind, x, z) in spawns {
        let mut y = 32.0;
        {
            let vw = world.resource::<VoxelWorld>();
            for cy in (0..CHUNK_HEIGHT as i32).rev() {
                if vw.get_block(x as i32, cy, z as i32).is_solid() {
                    y = (cy + 1) as f32;
                    break;
                }
            }
        }
        spawn_mob_entity(world, kind, Vec3::new(x, y, z));
    }
}

pub fn spawn_mob_entity(world: &mut World, kind: MobKind, pos: Vec3) -> Entity {
    let entity = world.spawn();
    let (max_hp, speed, half_extents, height, damage, range) = match kind {
        MobKind::Pig => (10.0, 2.2, Vec3::new(0.45, 0.45, 0.45), 0.9, 0.0, 0.0),
        MobKind::Sheep => (8.0, 2.1, Vec3::new(0.45, 0.65, 0.45), 1.3, 0.0, 0.0),
        MobKind::Zombie => (20.0, 2.65, Vec3::new(0.3, 0.9, 0.3), 1.8, 3.0, 1.75),
    };

    world.insert_component(
        entity,
        Transform {
            position: pos,
            yaw: 0.0,
            pitch: 0.0,
        },
    );
    world.insert_component(entity, Velocity::default());
    world.insert_component(
        entity,
        Collider {
            half_extents,
            standing_height: height,
            sneaking_height: height,
            on_ground: false,
            sneaking: false,
        },
    );
    world.insert_component(entity, Health::new(max_hp));
    world.insert_component(
        entity,
        Mob {
            kind,
            move_speed: speed,
            jump_velocity: 8.2,
            gravity: 28.0,
        },
    );
    world.insert_component(
        entity,
        MobAi {
            target: None,
            path: Vec::new(),
            path_index: 0,
            repath_timer: (entity as f32) * 0.13,
            wander_timer: 1.5 + (entity as f32) * 0.4,
            wander_dir: Vec3::new(1.0, 0.0, 0.0),
            panic_timer: 0.0,
        },
    );
    world.insert_component(
        entity,
        Combat {
            attack_damage: damage,
            attack_range: range,
            attack_cooldown: 1.1,
            cooldown_timer: 0.0,
        },
    );
    world.insert_component(entity, RiggedPose::default());

    entity
}

/// Atualiza IA básica (perambulação/pânico para passivos; perseguição A* e combate para hostis).
pub fn mob_ai_system(world: &mut World) {
    if !world.resource::<GameState>().is_playing() {
        return;
    }

    let dt = world.resource::<Time>().delta;
    let is_day = world.resource::<WorldTime>().sun_direction.y > 0.25;

    let player_info = world.get_storage::<Player>().and_then(|players| {
        let (pe, _) = players.iter().next()?;
        let pt = world.get_storage::<Transform>()?.get(pe)?;
        let ph = world.get_storage::<Health>()?.get(pe)?;
        Some((pe, pt.position, ph.current > 0.0))
    });

    let mob_entities: Vec<Entity> = world
        .get_storage::<Mob>()
        .map(|s| s.iter().map(|(e, _)| e).collect())
        .unwrap_or_default();

    let mut pending_attacks: Vec<(Entity, Entity, f32, Vec3)> = Vec::new();
    let mut dead_mobs: Vec<(Entity, MobKind, Vec3)> = Vec::new();

    for entity in mob_entities {
        let mut health = *world.get_storage::<Health>().unwrap().get(entity).unwrap();
        health.tick(dt);
        *world
            .get_storage_mut::<Health>()
            .unwrap()
            .get_mut(entity)
            .unwrap() = health;

        let pos = world
            .get_storage::<Transform>()
            .unwrap()
            .get(entity)
            .unwrap()
            .position;
        let mob = *world.get_storage::<Mob>().unwrap().get(entity).unwrap();

        if health.is_dead() {
            dead_mobs.push((entity, mob.kind, pos));
            continue;
        }

        // Dano solar leve em zumbis expostos durante o dia pleno
        if mob.kind == MobKind::Zombie && is_day {
            let sky = world.resource::<VoxelWorld>().get_skylight(
                pos.x.floor() as i32,
                (pos.y + 1.5).floor() as i32,
                pos.z.floor() as i32,
            );
            if sky >= 14 && health.invuln_timer <= 0.0 {
                if let Some(h) = world.get_storage_mut::<Health>().unwrap().get_mut(entity) {
                    h.apply_damage(1.0);
                }
            }
        }

        let col = *world
            .get_storage::<Collider>()
            .unwrap()
            .get(entity)
            .unwrap();
        let mut ai = world
            .get_storage::<MobAi>()
            .unwrap()
            .get(entity)
            .unwrap()
            .clone();
        let mut combat = *world.get_storage::<Combat>().unwrap().get(entity).unwrap();
        combat.cooldown_timer = (combat.cooldown_timer - dt).max(0.0);

        ai.repath_timer = (ai.repath_timer - dt).max(0.0);
        ai.panic_timer = (ai.panic_timer - dt).max(0.0);

        let mut desired_dir = Vec3::default();
        let mut speed_mult = 1.0;

        if mob.kind.is_hostile() {
            // Aquisição e perda de alvo
            if let Some((pe, p_pos, p_alive)) = player_info {
                let d_vec = p_pos.sub(pos);
                let dist = (d_vec.x * d_vec.x + d_vec.y * d_vec.y + d_vec.z * d_vec.z).sqrt();
                if p_alive && dist <= AGGRO_RANGE {
                    ai.target = Some(pe);
                } else if !p_alive || dist > DEAGGRO_RANGE {
                    ai.target = None;
                    ai.path.clear();
                }

                if ai.target == Some(pe) {
                    if ai.repath_timer <= 0.0 {
                        ai.repath_timer = PATH_RECOMPUTE_INTERVAL;
                        let start = [
                            pos.x.floor() as i32,
                            pos.y.floor() as i32,
                            pos.z.floor() as i32,
                        ];
                        let goal = [
                            p_pos.x.floor() as i32,
                            p_pos.y.floor() as i32,
                            p_pos.z.floor() as i32,
                        ];
                        let vw = world.resource::<VoxelWorld>();
                        ai.path = find_voxel_path(vw, start, goal, MAX_ASTAR_NODES);
                        ai.path_index = 0;
                    }

                    // Segue waypoints do caminho A*
                    if ai.path_index < ai.path.len() {
                        let wp = ai.path[ai.path_index];
                        let target_pt = Vec3::new(wp[0] as f32 + 0.5, pos.y, wp[2] as f32 + 0.5);
                        let to_wp = target_pt.sub(pos);
                        let horiz_dist = (to_wp.x * to_wp.x + to_wp.z * to_wp.z).sqrt();
                        if horiz_dist < 0.45 {
                            ai.path_index += 1;
                        } else {
                            desired_dir = Vec3::new(to_wp.x, 0.0, to_wp.z).normalize();
                        }
                    } else {
                        desired_dir = Vec3::new(d_vec.x, 0.0, d_vec.z).normalize();
                    }

                    // Ataque corpo a corpo quando dentro do alcance
                    if dist <= combat.attack_range && combat.cooldown_timer <= 0.0 {
                        combat.cooldown_timer = combat.attack_cooldown;
                        let knock = Vec3::new(d_vec.x, 0.0, d_vec.z).normalize();
                        pending_attacks.push((entity, pe, combat.attack_damage, knock));
                    }
                }
            }
        } else if ai.panic_timer > 0.0 {
            // Fuga em pânico após levar dano
            speed_mult = 1.65;
            desired_dir = ai.wander_dir;
        } else {
            // Perambulação pacífica
            ai.wander_timer -= dt;
            if ai.wander_timer <= 0.0 {
                let seed =
                    (entity as f32 * 2.17 + world.resource::<WorldTime>().elapsed * 3.1).sin();
                let seed2 =
                    (entity as f32 * 5.43 + world.resource::<WorldTime>().elapsed * 1.9).cos();
                if seed > -0.25 {
                    let angle = seed2 * std::f32::consts::PI;
                    ai.wander_dir = Vec3::new(angle.cos(), 0.0, angle.sin()).normalize();
                    ai.wander_timer = 1.8 + seed.abs() * 2.2;
                } else {
                    ai.wander_dir = Vec3::default();
                    ai.wander_timer = 1.4 + seed2.abs() * 2.0;
                }
            }
            desired_dir = ai.wander_dir;
        }

        // Auto-salto ao encontrar degrau de 1 bloco à frente
        let mut jump_now = false;
        if desired_dir.dot(desired_dir) > 0.01 && col.on_ground {
            let probe = Vec3::new(
                pos.x + desired_dir.x * (col.half_extents.x + 0.35),
                pos.y,
                pos.z + desired_dir.z * (col.half_extents.z + 0.35),
            );
            let vw = world.resource::<VoxelWorld>();
            if collides_world(vw, probe, &col) {
                let step_up = Vec3::new(probe.x, pos.y + 1.05, probe.z);
                if !collides_world(vw, step_up, &col) {
                    jump_now = true;
                }
            }
        }

        {
            let vel = world
                .get_storage_mut::<Velocity>()
                .unwrap()
                .get_mut(entity)
                .unwrap();
            vel.linear.x = desired_dir.x * mob.move_speed * speed_mult;
            vel.linear.z = desired_dir.z * mob.move_speed * speed_mult;
            if jump_now {
                vel.linear.y = mob.jump_velocity;
            } else {
                vel.linear.y -= mob.gravity * dt;
            }
        }

        if desired_dir.dot(desired_dir) > 0.01 {
            if let Some(t) = world
                .get_storage_mut::<Transform>()
                .unwrap()
                .get_mut(entity)
            {
                t.yaw = desired_dir.z.atan2(desired_dir.x).to_degrees();
            }
        }

        *world
            .get_storage_mut::<MobAi>()
            .unwrap()
            .get_mut(entity)
            .unwrap() = ai;
        *world
            .get_storage_mut::<Combat>()
            .unwrap()
            .get_mut(entity)
            .unwrap() = combat;
    }

    // Aplica ataques corpo a corpo dos mobs no jogador
    for (attacker, target, dmg, knock_dir) in pending_attacks {
        let applied = world
            .get_storage_mut::<Health>()
            .and_then(|s| s.get_mut(target))
            .is_some_and(|h| h.apply_damage(dmg));

        if applied {
            if let Some(vel) = world
                .get_storage_mut::<Velocity>()
                .and_then(|s| s.get_mut(target))
            {
                vel.linear.x += knock_dir.x * 5.2;
                vel.linear.y = 3.8;
                vel.linear.z += knock_dir.z * 5.2;
            }
            if let Some(pose) = world
                .get_storage_mut::<RiggedPose>()
                .and_then(|s| s.get_mut(attacker))
            {
                pose.swing_progress = 1.0;
            }
        }
    }

    // Despawna mobs mortos e gera drops de carne/itens
    for (entity, kind, pos) in dead_mobs {
        let drop_center = pos.add(Vec3::new(0.0, 0.5, 0.0));
        match kind {
            MobKind::Pig => spawn_drop_entity(world, drop_center, ItemId::RawPorkchop, 1),
            MobKind::Sheep => spawn_drop_entity(world, drop_center, ItemId::RawMutton, 1),
            MobKind::Zombie => spawn_drop_entity(world, drop_center, ItemId::RottenFlesh, 1),
        }
        world.despawn(entity);
    }
}

/// Física, colisão voxel e atualização das poses articuladas dos mobs.
pub fn mob_physics_system(world: &mut World) {
    if !world.resource::<GameState>().is_playing() {
        return;
    }

    let dt = world.resource::<Time>().delta;

    let mob_entities: Vec<Entity> = world
        .get_storage::<Mob>()
        .map(|s| s.iter().map(|(e, _)| e).collect())
        .unwrap_or_default();

    for entity in mob_entities {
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
        let kind = world
            .get_storage::<Mob>()
            .unwrap()
            .get(entity)
            .unwrap()
            .kind;

        {
            let vw = world.resource::<VoxelWorld>();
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

        if let Some(pose) = world
            .get_storage_mut::<RiggedPose>()
            .and_then(|s| s.get_mut(entity))
        {
            let horiz_speed = (vel.x * vel.x + vel.z * vel.z).sqrt();
            pose.update(dt, horiz_speed, kind.is_hostile());
        }
    }
}

// --- Pathfinding A* 3D em grade voxel (suporta plano e degraus de +-1 bloco) ---

#[derive(Copy, Clone, Eq, PartialEq)]
struct AStarNode {
    f_score: i32,
    pos: [i32; 3],
}

impl Ord for AStarNode {
    fn cmp(&self, other: &Self) -> Ordering {
        other.f_score.cmp(&self.f_score)
    }
}

impl PartialOrd for AStarNode {
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}

pub fn find_voxel_path(
    vw: &VoxelWorld,
    start: [i32; 3],
    goal: [i32; 3],
    max_nodes: usize,
) -> Vec<[i32; 3]> {
    if start == goal {
        return Vec::new();
    }

    let mut open = BinaryHeap::new();
    let mut came_from: HashMap<[i32; 3], [i32; 3]> = HashMap::new();
    let mut g_score: HashMap<[i32; 3], i32> = HashMap::new();

    g_score.insert(start, 0);
    open.push(AStarNode {
        f_score: heuristic(start, goal),
        pos: start,
    });

    let dirs: [(i32, i32); 4] = [(1, 0), (-1, 0), (0, 1), (0, -1)];
    let mut visited = 0usize;
    let mut best_node = start;
    let mut best_h = heuristic(start, goal);

    while let Some(current) = open.pop() {
        visited += 1;
        let c = current.pos;

        let h = heuristic(c, goal);
        if h < best_h {
            best_h = h;
            best_node = c;
        }

        if h <= 1 || visited >= max_nodes {
            return reconstruct_path(&came_from, best_node);
        }

        let cur_g = *g_score.get(&c).unwrap_or(&i32::MAX);

        for (dx, dz) in dirs {
            let nx = c[0] + dx;
            let nz = c[2] + dz;

            // Testa mesmo nível, subir 1 bloco ou descer 1..2 blocos
            for dy in [0, 1, -1, -2] {
                let ny = c[1] + dy;
                if !is_walkable_cell(vw, nx, ny, nz) {
                    continue;
                }
                // Para subir degrau, verifica espaço livre acima da cabeça na origem
                if dy == 1 && vw.get_block(c[0], c[1] + 2, c[2]).is_solid() {
                    continue;
                }

                let next = [nx, ny, nz];
                let step_cost = if dy == 0 { 10 } else { 16 };
                let tentative_g = cur_g + step_cost;

                if tentative_g < *g_score.get(&next).unwrap_or(&i32::MAX) {
                    came_from.insert(next, c);
                    g_score.insert(next, tentative_g);
                    open.push(AStarNode {
                        f_score: tentative_g + heuristic(next, goal),
                        pos: next,
                    });
                }
                break;
            }
        }
    }

    reconstruct_path(&came_from, best_node)
}

#[inline]
fn heuristic(a: [i32; 3], b: [i32; 3]) -> i32 {
    ((a[0] - b[0]).abs() + (a[1] - b[1]).abs() + (a[2] - b[2]).abs()) * 10
}

#[inline]
fn is_walkable_cell(vw: &VoxelWorld, x: i32, y: i32, z: i32) -> bool {
    if y <= 0 || y + 1 >= CHUNK_HEIGHT as i32 {
        return false;
    }
    vw.get_block(x, y - 1, z).is_solid()
        && !vw.get_block(x, y, z).is_solid()
        && !vw.get_block(x, y + 1, z).is_solid()
}

fn reconstruct_path(
    came_from: &HashMap<[i32; 3], [i32; 3]>,
    mut current: [i32; 3],
) -> Vec<[i32; 3]> {
    let mut path = Vec::new();
    while let Some(&prev) = came_from.get(&current) {
        path.push(current);
        current = prev;
    }
    path.reverse();
    path
}
