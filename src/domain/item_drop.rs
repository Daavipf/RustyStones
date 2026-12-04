use glam::Vec3;

use super::inventory::{Inventory, ItemId};
use super::physics::Aabb;
use super::ports::WorldAccess;

const DROP_GRAVITY: f32 = 22.0;
const DROP_SIZE: f32 = 0.28;
const MAGNET_RADIUS: f32 = 1.8;
const PICKUP_RADIUS: f32 = 0.65;
const PICKUP_DELAY: f32 = 0.35; // Pequeno atraso antes de ser sugado ao quebrar

#[derive(Debug, Clone)]
pub struct DroppedItem {
    pub item: ItemId,
    pub count: u8,
    pub position: Vec3,
    pub velocity: Vec3,
    pub age: f32,
    pub spin_angle: f32,
}

impl DroppedItem {
    pub fn spawn(item: ItemId, count: u8, block_center: Vec3, seed_offset: u32) -> Self {
        // Pequeno impulso horizontal determinístico para espalhar o drop
        let angle = (seed_offset as f32 * 2.39996) % std::f32::consts::TAU;
        let speed = 1.4;
        Self {
            item,
            count,
            position: block_center,
            velocity: Vec3::new(angle.cos() * speed, 3.6, angle.sin() * speed),
            age: 0.0,
            spin_angle: angle,
        }
    }
}

pub struct DropWorld {
    pub drops: Vec<DroppedItem>,
    spawn_counter: u32,
}

impl DropWorld {
    pub fn new() -> Self {
        Self {
            drops: Vec::new(),
            spawn_counter: 0,
        }
    }

    pub fn spawn_drop(&mut self, item: ItemId, count: u8, block_center: Vec3) {
        self.spawn_counter = self.spawn_counter.wrapping_add(1);
        self.drops.push(DroppedItem::spawn(
            item,
            count,
            block_center,
            self.spawn_counter,
        ));
    }

    pub fn update(
        &mut self,
        dt: f32,
        player_center: Vec3,
        inventory: &mut Inventory,
        world: &impl WorldAccess,
    ) {
        let mut i = 0;
        while i < self.drops.len() {
            let drop = &mut self.drops[i];
            drop.age += dt;
            drop.spin_angle = (drop.spin_angle + dt * 2.6) % std::f32::consts::TAU;

            let to_player = player_center - drop.position;
            let dist = to_player.length();

            // Coleta quando encosta no jogador
            if drop.age >= PICKUP_DELAY && dist < PICKUP_RADIUS {
                let leftover = inventory.add_item(drop.item, drop.count);
                if leftover == 0 {
                    self.drops.swap_remove(i);
                    continue;
                } else {
                    drop.count = leftover;
                }
            }

            // Atração magnética (< 1.8 blocos)
            if drop.age >= PICKUP_DELAY && dist < MAGNET_RADIUS && dist > 1e-4 {
                let pull_dir = to_player / dist;
                let pull_speed = 7.5 * (1.0 - dist / MAGNET_RADIUS) + 3.0;
                drop.velocity = pull_dir * pull_speed;
                drop.position += drop.velocity * dt;
            } else {
                // Física normal com gravidade, atrito e colisão AABB
                drop.velocity.y -= DROP_GRAVITY * dt;
                drop.velocity.x *= (1.0 - 5.0 * dt).max(0.0);
                drop.velocity.z *= (1.0 - 5.0 * dt).max(0.0);

                let half = DROP_SIZE * 0.5;

                // Eixo Y
                let dy = drop.velocity.y * dt;
                drop.position.y += dy;
                if Aabb::from_feet(
                    drop.position - Vec3::new(0.0, half, 0.0),
                    DROP_SIZE,
                    DROP_SIZE,
                )
                .intersects_world(world)
                {
                    drop.position.y -= dy;
                    if drop.velocity.y < -1.5 {
                        drop.velocity.y = -drop.velocity.y * 0.35; // Pequeno quique
                    } else {
                        drop.velocity.y = 0.0;
                    }
                }

                // Eixo X
                let dx = drop.velocity.x * dt;
                drop.position.x += dx;
                if Aabb::from_feet(
                    drop.position - Vec3::new(0.0, half, 0.0),
                    DROP_SIZE,
                    DROP_SIZE,
                )
                .intersects_world(world)
                {
                    drop.position.x -= dx;
                    drop.velocity.x = 0.0;
                }

                // Eixo Z
                let dz = drop.velocity.z * dt;
                drop.position.z += dz;
                if Aabb::from_feet(
                    drop.position - Vec3::new(0.0, half, 0.0),
                    DROP_SIZE,
                    DROP_SIZE,
                )
                .intersects_world(world)
                {
                    drop.position.z -= dz;
                    drop.velocity.z = 0.0;
                }
            }

            // Descarta drops que caírem no Void ou passarem de 5 minutos
            if drop.position.y < -16.0 || drop.age > 300.0 {
                self.drops.swap_remove(i);
            } else {
                i += 1;
            }
        }
    }
}
