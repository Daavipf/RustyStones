use super::super::block::BlockId;
use super::super::events::EventBus;
use super::super::inventory::{FoodType, ItemId};
use super::super::item_drop::DropWorld;
use super::super::pathfinding::is_walkable_stand;
use super::super::player::Player;
use super::super::ports::WorldAccess;
use super::super::raycast::{raycast_entity, EntityHit};
use super::super::world_time::WorldTime;
use super::{Entity, MobKind};
use glam::{IVec3, Vec3};

pub struct EntityWorld {
    pub entities: Vec<Entity>,
    next_id: u64,
    spawn_timer: f32,
    seed: u64,
}

impl EntityWorld {
    pub fn new(seed: u64) -> Self {
        Self {
            entities: Vec::with_capacity(32),
            next_id: 1,
            spawn_timer: 1.0,
            seed,
        }
    }

    pub fn spawn(&mut self, kind: MobKind, position: Vec3) -> u64 {
        let id = self.next_id;
        self.next_id += 1;
        self.entities
            .push(Entity::new(id, kind, position, self.seed));
        id
    }

    #[inline]
    pub fn raycast_entity(&self, origin: Vec3, dir: Vec3, max_dist: f32) -> Option<EntityHit> {
        raycast_entity(origin, dir, max_dist, &self.entities)
    }

    pub fn damage_entity(&mut self, id: u64, amount: f32, attacker_pos: Vec3) -> bool {
        if let Some(ent) = self.entities.iter_mut().find(|e| e.id == id) {
            return ent.take_damage(amount, attacker_pos);
        }
        false
    }

    pub fn update(
        &mut self,
        dt: f32,
        player: &mut Player,
        world: &impl WorldAccess,
        world_time: &WorldTime,
        drop_world: &mut DropWorld,
        events: &mut EventBus,
    ) {
        // Despawn de mobs muito distantes (> 72 blocos)
        let p_pos = player.position;
        self.entities
            .retain(|e| !e.health.is_dead() && e.position.distance_squared(p_pos) < 72.0 * 72.0);

        // Spawn natural periódico até o limite de 18 mobs ativos
        self.spawn_timer -= dt;
        if self.spawn_timer <= 0.0 {
            self.spawn_timer = 4.0;
            if self.entities.len() < 18 {
                self.try_spawn_near(p_pos, world, world_time);
            }
        }

        for ent in &mut self.entities {
            ent.update(dt, player, world, world_time, events);
            if ent.health.is_dead() {
                let drop_pos = ent.position + Vec3::new(0.0, 0.5, 0.0);
                match ent.kind {
                    MobKind::Pig => {
                        drop_world.spawn_drop(ItemId::Food(FoodType::CookedBeef), 1, drop_pos);
                    }
                    MobKind::Sheep => {
                        drop_world.spawn_drop(ItemId::Block(BlockId::Sand), 1, drop_pos);
                    }
                    MobKind::Zombie => {
                        drop_world.spawn_drop(ItemId::Food(FoodType::Apple), 1, drop_pos);
                    }
                }
            }
        }

        self.entities.retain(|e| !e.health.is_dead());
    }

    fn try_spawn_near(&mut self, center: Vec3, world: &impl WorldAccess, world_time: &WorldTime) {
        self.seed = self
            .seed
            .wrapping_mul(6364136223846793005)
            .wrapping_add(1442695040888963407);
        let angle = ((self.seed >> 40) as f32 / (1u64 << 24) as f32) * std::f32::consts::TAU;
        let dist = 16.0 + ((self.seed >> 24) & 0xF) as f32;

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
                // Noite na superfície ou caverna escura durante o dia -> monstros hostis
                Some(MobKind::Zombie)
            } else if effective_light >= 9 && ground_block == BlockId::Grass {
                // Dia iluminado na superfície gramada -> animais passivos
                if ((self.seed >> 16) & 1) == 0 {
                    Some(MobKind::Pig)
                } else {
                    Some(MobKind::Sheep)
                }
            } else {
                None
            };

            if let Some(kind) = chosen_kind {
                self.spawn(
                    kind,
                    Vec3::new(sx as f32 + 0.5, feet.y as f32, sz as f32 + 0.5),
                );
                break;
            }
        }
    }
}
