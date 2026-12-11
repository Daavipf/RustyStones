use crate::components::{DropItem, Player, Transform, Velocity};
use crate::ecs::{Entity, World};
use crate::items::{ItemId, PlayerInventory};
use crate::math::Vec3;
use crate::platform::Time;
use crate::systems::game_state::GameState;
use crate::voxel::VoxelWorld;

const DROP_GRAVITY: f32 = 22.0;
const DROP_HALF_SIZE: f32 = 0.14;
const MAGNET_RADIUS: f32 = 2.6;
const MAGNET_SPEED: f32 = 9.5;
const PICKUP_RADIUS: f32 = 0.85;

/// Spawna uma entidade física `DropItem` no mundo com impulso inicial leve.
pub fn spawn_drop_entity(world: &mut World, pos: Vec3, item: ItemId, count: u8) {
    if count == 0 {
        return;
    }

    let entity = world.spawn();
    let phase = (entity as f32) * 1.37;
    let vx = phase.cos() * 1.4;
    let vz = phase.sin() * 1.4;

    world.insert_component(
        entity,
        Transform {
            position: pos,
            yaw: 0.0,
            pitch: 0.0,
        },
    );
    world.insert_component(
        entity,
        Velocity {
            linear: Vec3::new(vx, 3.6, vz),
        },
    );
    world.insert_component(
        entity,
        DropItem {
            item,
            count,
            age: 0.0,
            pickup_delay: 0.35,
            bob_phase: phase,
        },
    );
}

/// Atualiza física de gravidade/colisão, rotação visual, ímã em direção ao jogador e coleta no inventário.
pub fn drop_item_system(world: &mut World) {
    if !world.resource::<GameState>().is_playing() {
        return;
    }

    let dt = world.resource::<Time>().delta;

    let player_info = world.get_storage::<Player>().and_then(|players| {
        let (pe, _) = players.iter().next()?;
        let pt = world.get_storage::<Transform>()?.get(pe)?;
        Some((pe, pt.position.add(Vec3::new(0.0, 0.75, 0.0))))
    });

    let drop_entities: Vec<Entity> = world
        .get_storage::<DropItem>()
        .map(|s| s.iter().map(|(e, _)| e).collect())
        .unwrap_or_default();

    let mut to_despawn = Vec::new();

    for entity in drop_entities {
        let mut drop = *world
            .get_storage::<DropItem>()
            .unwrap()
            .get(entity)
            .unwrap();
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

        drop.age += dt;
        drop.pickup_delay = (drop.pickup_delay - dt).max(0.0);

        let mut magnetized = false;
        if let Some((player_entity, player_center)) = player_info {
            let to_player = player_center.sub(pos);
            let dist = to_player.dot(to_player).sqrt();

            if drop.pickup_delay <= 0.0 && dist <= PICKUP_RADIUS {
                if let Some(inv_storage) = world.get_storage_mut::<PlayerInventory>() {
                    if let Some(inv) = inv_storage.get_mut(player_entity) {
                        let rem = inv.try_add_item(drop.item, drop.count);
                        if rem == 0 {
                            to_despawn.push(entity);
                            continue;
                        } else {
                            drop.count = rem;
                        }
                    }
                }
            } else if drop.pickup_delay <= 0.0 && dist <= MAGNET_RADIUS && dist > 1e-4 {
                let pull = to_player.scale(1.0 / dist).scale(MAGNET_SPEED);
                vel = pull;
                magnetized = true;
            }
        }

        if !magnetized {
            vel.y -= DROP_GRAVITY * dt;
            vel.x *= (1.0 - 4.0 * dt).max(0.0);
            vel.z *= (1.0 - 4.0 * dt).max(0.0);
        }

        // Integração com colisão simples no terreno voxel
        {
            let vw = world.resource::<VoxelWorld>();

            pos.y += vel.y * dt;
            if drop_collides_voxel(vw, pos) {
                if vel.y < 0.0 {
                    pos.y = pos.y.floor() + 1.0 + DROP_HALF_SIZE;
                }
                vel.y = 0.0;
            }

            pos.x += vel.x * dt;
            if drop_collides_voxel(vw, pos) {
                pos.x -= vel.x * dt;
                vel.x = 0.0;
            }

            pos.z += vel.z * dt;
            if drop_collides_voxel(vw, pos) {
                pos.z -= vel.z * dt;
                vel.z = 0.0;
            }
        }

        if let Some(t) = world
            .get_storage_mut::<Transform>()
            .unwrap()
            .get_mut(entity)
        {
            t.position = pos;
            t.yaw = (t.yaw + 95.0 * dt) % 360.0;
        }
        if let Some(v) = world.get_storage_mut::<Velocity>().unwrap().get_mut(entity) {
            v.linear = vel;
        }
        if let Some(d) = world.get_storage_mut::<DropItem>().unwrap().get_mut(entity) {
            *d = drop;
        }
    }

    for entity in to_despawn {
        world.despawn(entity);
    }
}

#[inline]
fn drop_collides_voxel(vw: &VoxelWorld, pos: Vec3) -> bool {
    let bx = pos.x.floor() as i32;
    let by = (pos.y - DROP_HALF_SIZE).floor() as i32;
    let bz = pos.z.floor() as i32;
    vw.get_block(bx, by, bz).is_solid()
}
