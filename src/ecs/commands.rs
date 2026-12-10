// src/ecs/commands.rs
use glam::Vec3;

use super::{EntityId, World};
use crate::components::mobs::MobKind;
use crate::components::{
    Collider, DropComponent, Health, HostileTag, MobBrain, NavPath, Transform, Velocity,
    WalkAnimation, DROP_SIZE,
};

use crate::domain::inventory::ItemId;

/// Recurso para agendar despawns seguros ao final de um estágio.
#[derive(Default)]
pub struct DespawnQueue {
    pub entities: Vec<EntityId>,
}

impl DespawnQueue {
    #[inline]
    pub fn push(&mut self, entity: EntityId) {
        self.entities.push(entity);
    }

    pub fn flush(&mut self, world: &mut World) {
        for entity in self.entities.drain(..) {
            world.despawn(entity);
        }
    }
}

/// Recurso global de estado do spawner de mobs.
pub struct MobSpawnerState {
    pub spawn_timer: f32,
    pub seed: u64,
    pub drop_counter: u32,
}

impl MobSpawnerState {
    pub fn new(seed: u64) -> Self {
        Self {
            spawn_timer: 1.0,
            seed,
            drop_counter: 0,
        }
    }
}

/// Instancia uma entidade de item dropado diretamente no `ecs::World`.
pub fn spawn_drop_entity(
    world: &mut World,
    item: ItemId,
    count: u8,
    block_center: Vec3,
    seed_offset: u32,
) -> EntityId {
    let angle = (seed_offset as f32 * 2.39996) % std::f32::consts::TAU;
    let speed = 1.4;
    let entity = world.spawn();

    world.insert(entity, Transform::new(block_center, angle));
    world.insert(
        entity,
        Velocity(Vec3::new(angle.cos() * speed, 3.6, angle.sin() * speed)),
    );
    world.insert(entity, Collider::new(DROP_SIZE, DROP_SIZE));
    world.insert(entity, DropComponent::new(item, count, angle));
    entity
}

/// Instancia uma entidade de Mob (Pig, Sheep, Zombie) diretamente no `ecs::World`.
pub fn spawn_mob_entity(world: &mut World, kind: MobKind, position: Vec3, seed: u64) -> EntityId {
    let entity = world.spawn();
    let (w, h) = kind.dimensions();
    let initial_path_timer = (entity.index as f32 * 0.07) % 0.25;

    world.insert(entity, Transform::new(position, 0.0));
    world.insert(entity, Velocity::default());
    world.insert(entity, Collider::new(w, h));
    world.insert(entity, Health::new(kind.max_health()));
    world.insert(entity, MobBrain::new(kind, seed, entity.index));
    world.insert(entity, NavPath::new(initial_path_timer));
    world.insert(entity, WalkAnimation::default());

    if kind.is_hostile() {
        world.insert(entity, HostileTag);
    }
    entity
}

pub fn reset_ecs_world_entities(world: &mut World, seed: u64, pig_pos: Vec3, sheep_pos: Vec3) {
    let mut to_despawn = Vec::new();
    if let Some(mobs) = world.storage::<MobBrain>() {
        for (idx, _) in mobs.iter() {
            if let Some(eid) = world.entity_at_index(idx) {
                to_despawn.push(eid);
            }
        }
    }
    if let Some(drops) = world.storage::<DropComponent>() {
        for (idx, _) in drops.iter() {
            if let Some(eid) = world.entity_at_index(idx) {
                to_despawn.push(eid);
            }
        }
    }
    for eid in to_despawn {
        world.despawn(eid);
    }

    world.insert_resource(MobSpawnerState::new(seed));
    spawn_mob_entity(world, MobKind::Pig, pig_pos, seed);
    spawn_mob_entity(world, MobKind::Sheep, sheep_pos, seed);
}
