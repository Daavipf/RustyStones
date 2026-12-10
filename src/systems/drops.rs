// src/systems/drops.rs
use glam::Vec3;

use crate::components::{DropComponent, Transform, Velocity, DROP_SIZE};
use crate::domain::inventory::Inventory;
use crate::domain::physics::resolve_axis_collisions;
use crate::domain::ports::WorldAccess;
use crate::ecs::{DespawnQueue, EntityId, FrameDelta, World};

const DROP_GRAVITY: f32 = 22.0;
const MAGNET_RADIUS: f32 = 1.8;
const PICKUP_RADIUS: f32 = 0.65;
const PICKUP_DELAY: f32 = 0.35;

/// Executa física, atração magnética e coleta de todos os `DropComponent` ativos.
pub fn step_drops_ecs(
    ecs: &mut World,
    dt: f32,
    player_center: Vec3,
    inventory: &mut Inventory,
    voxel_world: &impl WorldAccess,
) {
    let half = DROP_SIZE * 0.5;
    let mut despawns = DespawnQueue::default();

    // Coleta os índices ativos para iterar sem conflito de empréstimo entre storages
    let active_drops: Vec<u32> = match ecs.storage::<DropComponent>() {
        Some(s) => s.iter().map(|(idx, _)| idx).collect(),
        None => return,
    };

    for idx in active_drops {
        let Some(drop) = ecs
            .storage_mut::<DropComponent>()
            .and_then(|s| s.get_mut(idx))
        else {
            continue;
        };
        drop.age += dt;
        drop.spin_angle = (drop.spin_angle + dt * 2.6) % std::f32::consts::TAU;
        let age = drop.age;
        let item = drop.item;
        let count = drop.count;

        let pos = match ecs.storage::<Transform>().and_then(|s| s.get(idx)) {
            Some(t) => t.position,
            None => continue,
        };

        let to_player = player_center - pos;
        let dist = to_player.length();

        // 1. Coleta ao encostar no jogador
        if age >= PICKUP_DELAY && dist < PICKUP_RADIUS {
            let leftover = inventory.add_item(item, count);
            if leftover == 0 {
                if let Some(eid) = ecs.entity_at_index(idx) {
                    despawns.push(eid);
                }
                continue;
            } else if let Some(d) = ecs
                .storage_mut::<DropComponent>()
                .and_then(|s| s.get_mut(idx))
            {
                d.count = leftover;
            }
        }

        // 2. Atração magnética ou física AABB
        let mut vel = ecs
            .storage::<Velocity>()
            .and_then(|s| s.get(idx))
            .map(|v| v.0)
            .unwrap_or(Vec3::ZERO);
        let mut new_pos = pos;

        if age >= PICKUP_DELAY && dist < MAGNET_RADIUS && dist > 1e-4 {
            let pull_dir = to_player / dist;
            let pull_speed = 7.5 * (1.0 - dist / MAGNET_RADIUS) + 3.0;
            vel = pull_dir * pull_speed;
            new_pos += vel * dt;
        } else {
            vel.y -= DROP_GRAVITY * dt;
            vel.x *= (1.0 - 5.0 * dt).max(0.0);
            vel.z *= (1.0 - 5.0 * dt).max(0.0);

            let pre_impact_vy = vel.y;
            let mut feet_pos = new_pos - Vec3::new(0.0, half, 0.0);

            let (on_ground, _) = resolve_axis_collisions(
                &mut feet_pos,
                &mut vel,
                DROP_SIZE,
                DROP_SIZE,
                dt,
                voxel_world,
            );

            new_pos = feet_pos + Vec3::new(0.0, half, 0.0);
            if on_ground && pre_impact_vy < -1.5 {
                vel.y = -pre_impact_vy * 0.35;
            }
        }

        if let Some(t) = ecs.storage_mut::<Transform>().and_then(|s| s.get_mut(idx)) {
            t.position = new_pos;
        }
        if let Some(v) = ecs.storage_mut::<Velocity>().and_then(|s| s.get_mut(idx)) {
            v.0 = vel;
        }

        if new_pos.y < -16.0 || age > 300.0 {
            if let Some(eid) = ecs.entity_at_index(idx) {
                despawns.push(eid);
            }
        }
    }

    despawns.flush(ecs);
}
