use super::block::BlockId;
use super::events::EventBus;
use super::health::{DamageSource, Health};
use super::inventory::{FoodType, ItemId};
use super::item_drop::DropWorld;
use super::pathfinding::{find_voxel_path, is_walkable_stand};
use super::physics::Aabb;
use super::player::Player;
use super::ports::WorldAccess;
use glam::{IVec3, Vec3};

const MOB_GRAVITY: f32 = 28.0;
const MOB_JUMP_VELOCITY: f32 = 8.4;
const PATH_RECALC_INTERVAL: f32 = 0.25; // 4 Hz
const ASTAR_MAX_NODES: usize = 64;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MobKind {
    Pig,
    Sheep,
    Zombie,
}

impl MobKind {
    #[inline]
    pub fn is_hostile(self) -> bool {
        matches!(self, MobKind::Zombie)
    }

    #[inline]
    pub fn max_health(self) -> f32 {
        match self {
            MobKind::Pig => 10.0,
            MobKind::Sheep => 8.0,
            MobKind::Zombie => 20.0,
        }
    }

    #[inline]
    pub fn dimensions(self) -> (f32, f32) {
        match self {
            MobKind::Pig => (0.85, 0.9),
            MobKind::Sheep => (0.85, 1.25),
            MobKind::Zombie => (0.6, 1.8),
        }
    }

    #[inline]
    pub fn walk_speed(self) -> f32 {
        match self {
            MobKind::Pig => 2.1,
            MobKind::Sheep => 2.0,
            MobKind::Zombie => 2.75,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum MobState {
    Idle { timer: f32 },
    Wander { target: Vec3, timer: f32 },
    Flee { away_dir: Vec3, timer: f32 },
    Chase,
}

pub struct Entity {
    pub id: u64,
    pub kind: MobKind,
    pub position: Vec3,
    pub velocity: Vec3,
    pub yaw: f32,
    pub on_ground: bool,
    pub health: Health,
    pub state: MobState,
    pub walk_anim_phase: f32,

    path: Vec<IVec3>,
    path_timer: f32,
    attack_cooldown: f32,
    rng_state: u64,
}

impl Entity {
    pub fn new(id: u64, kind: MobKind, position: Vec3, seed: u64) -> Self {
        Self {
            id,
            kind,
            position,
            velocity: Vec3::ZERO,
            yaw: 0.0,
            on_ground: false,
            health: Health::new(kind.max_health()),
            state: MobState::Idle { timer: 1.5 },
            walk_anim_phase: 0.0,
            path: Vec::new(),
            path_timer: (id as f32 * 0.07) % PATH_RECALC_INTERVAL, // Escalonado entre mobs
            attack_cooldown: 0.0,
            rng_state: seed ^ (id.wrapping_mul(0x9E3779B97F4A7C15)),
        }
    }

    fn next_rand_f32(&mut self) -> f32 {
        self.rng_state = self
            .rng_state
            .wrapping_mul(6364136223846793005)
            .wrapping_add(1442695040888963407);
        ((self.rng_state >> 40) as f32) / (1u64 << 24) as f32
    }

    #[inline]
    pub fn aabb(&self) -> Aabb {
        let (w, h) = self.kind.dimensions();
        Aabb::from_feet(self.position, w, h)
    }

    pub fn take_damage(&mut self, amount: f32, attacker_pos: Vec3) -> bool {
        let applied = self.health.damage(amount, DamageSource::EntityAttack);
        if applied > 0.0 {
            let mut away = Vec3::new(
                self.position.x - attacker_pos.x,
                0.0,
                self.position.z - attacker_pos.z,
            );
            if away.length_squared() > 1e-4 {
                away = away.normalize();
            } else {
                away = Vec3::X;
            }

            // Knockback físico
            self.velocity.x = away.x * 5.2;
            self.velocity.z = away.z * 5.2;
            if self.on_ground {
                self.velocity.y = 4.2;
                self.on_ground = false;
            }

            // Mobs passivos entram em estado Flee por 4 segundos
            if !self.kind.is_hostile() {
                self.state = MobState::Flee {
                    away_dir: away,
                    timer: 4.0,
                };
                self.path.clear();
            } else {
                self.state = MobState::Chase;
            }
            return true;
        }
        false
    }

    pub fn update(
        &mut self,
        dt: f32,
        player: &mut Player,
        world: &impl WorldAccess,
        events: &mut EventBus,
    ) {
        self.health.tick(dt);
        if self.attack_cooldown > 0.0 {
            self.attack_cooldown = (self.attack_cooldown - dt).max(0.0);
        }

        let to_player = player.position - self.position;
        let dist_to_player = to_player.length();

        // 1. Transições de Estado (State Pattern)
        if self.kind.is_hostile() {
            if dist_to_player <= 16.0 {
                self.state = MobState::Chase;
            } else if dist_to_player > 22.0 {
                if !matches!(self.state, MobState::Idle { .. }) {
                    self.state = MobState::Idle { timer: 2.0 };
                    self.path.clear();
                }
            }
        } else {
            match self.state {
                MobState::Idle { mut timer } => {
                    timer -= dt;
                    if timer <= 0.0 {
                        // Escolhe ponto aleatório num raio de 8 blocos
                        let angle = self.next_rand_f32() * std::f32::consts::TAU;
                        let radius = 3.0 + self.next_rand_f32() * 5.0;
                        let tx = (self.position.x + angle.cos() * radius).floor() as i32;
                        let tz = (self.position.z + angle.sin() * radius).floor() as i32;

                        let mut found_target = None;
                        for dy in -3..=3 {
                            let cand = IVec3::new(tx, self.position.y.floor() as i32 + dy, tz);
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
                            let wander_time = 3.0 + self.next_rand_f32() * 2.0;
                            self.state = MobState::Wander {
                                target,
                                timer: wander_time,
                            };
                            self.path_timer = 0.0; // Força cálculo inicial imediato
                        } else {
                            self.state = MobState::Idle {
                                timer: 2.0 + self.next_rand_f32() * 2.0,
                            };
                        }
                    } else {
                        self.state = MobState::Idle { timer };
                    }
                }
                MobState::Wander { target, mut timer } => {
                    timer -= dt;
                    let horiz_dist =
                        Vec3::new(target.x - self.position.x, 0.0, target.z - self.position.z)
                            .length();
                    if timer <= 0.0 || horiz_dist < 0.6 {
                        self.state = MobState::Idle {
                            timer: 3.0 + self.next_rand_f32() * 2.0,
                        };
                        self.path.clear();
                    } else {
                        self.state = MobState::Wander { target, timer };
                    }
                }
                MobState::Flee {
                    away_dir,
                    mut timer,
                } => {
                    timer -= dt;
                    if timer <= 0.0 {
                        self.state = MobState::Idle { timer: 2.0 };
                    } else {
                        self.state = MobState::Flee { away_dir, timer };
                    }
                }
                MobState::Chase => {}
            }
        }

        // 2. Navegação (A* a 4 Hz + Steering direto nos intervalos)
        let (wish_dir, speed_mult) = match self.state {
            MobState::Idle { .. } => (Vec3::ZERO, 0.0),
            MobState::Flee { away_dir, .. } => (away_dir, 1.55),
            MobState::Wander { target, .. } => {
                self.update_path_to(dt, target, world);
                (self.steering_direction(target), 0.75)
            }
            MobState::Chase => {
                self.update_path_to(dt, player.position, world);
                (self.steering_direction(player.position), 1.0)
            }
        };

        let target_speed = self.kind.walk_speed() * speed_mult;
        let accel = if self.on_ground { 24.0 } else { 8.0 };
        self.velocity.x += (wish_dir.x * target_speed - self.velocity.x) * (accel * dt).min(1.0);
        self.velocity.z += (wish_dir.z * target_speed - self.velocity.z) * (accel * dt).min(1.0);

        if wish_dir.length_squared() > 0.01 {
            self.yaw = wish_dir.z.atan2(wish_dir.x);
        }

        // 3. Física AABB Compartilhada + Pulo Automático em Degraus de 1 Bloco
        self.velocity.y -= MOB_GRAVITY * dt;
        let (w, h) = self.kind.dimensions();

        let dy = self.velocity.y * dt;
        self.position.y += dy;
        if Aabb::from_feet(self.position, w, h).intersects_world(world) {
            self.position.y -= dy;
            if dy < 0.0 {
                self.on_ground = true;
            }
            self.velocity.y = 0.0;
        } else if dy.abs() > 1e-4 {
            self.on_ground = false;
        }

        let dx = self.velocity.x * dt;
        let dz = self.velocity.z * dt;
        let mut hit_horizontal_wall = false;

        self.position.x += dx;
        if Aabb::from_feet(self.position, w, h).intersects_world(world) {
            self.position.x -= dx;
            self.velocity.x = 0.0;
            hit_horizontal_wall = true;
        }

        self.position.z += dz;
        if Aabb::from_feet(self.position, w, h).intersects_world(world) {
            self.position.z -= dz;
            self.velocity.z = 0.0;
            hit_horizontal_wall = true;
        }

        // Se colidiu com um obstáculo enquanto tenta andar, verifica se é um degrau de 1 bloco e pula
        if hit_horizontal_wall && self.on_ground && wish_dir.length_squared() > 0.05 {
            let probe_pos = self.position + Vec3::new(wish_dir.x * 0.45, 1.05, wish_dir.z * 0.45);
            if !Aabb::from_feet(probe_pos, w, h).intersects_world(world) {
                self.velocity.y = MOB_JUMP_VELOCITY;
                self.on_ground = false;
            }
        }

        let horiz_speed = Vec3::new(self.velocity.x, 0.0, self.velocity.z).length();
        if horiz_speed > 0.15 {
            self.walk_anim_phase += horiz_speed * dt * 4.5;
        } else {
            self.walk_anim_phase = 0.0;
        }

        // 4. Ataque Corpo a Corpo de Mobs Agressivos
        if self.kind.is_hostile() && dist_to_player < 1.35 && self.attack_cooldown <= 0.0 {
            if player.apply_external_damage(3.0, DamageSource::EntityAttack, events) {
                self.attack_cooldown = 1.0;
                let mut kb = Vec3::new(to_player.x, 0.0, to_player.z);
                if kb.length_squared() > 1e-4 {
                    kb = kb.normalize();
                    player.velocity.x += kb.x * 4.5;
                    player.velocity.z += kb.z * 4.5;
                }
            }
        }
    }

    fn update_path_to(&mut self, dt: f32, target: Vec3, world: &impl WorldAccess) {
        self.path_timer -= dt;
        if self.path_timer <= 0.0 {
            self.path_timer = PATH_RECALC_INTERVAL;
            let start = IVec3::new(
                self.position.x.floor() as i32,
                (self.position.y + 0.1).floor() as i32,
                self.position.z.floor() as i32,
            );
            let goal = IVec3::new(
                target.x.floor() as i32,
                (target.y + 0.1).floor() as i32,
                target.z.floor() as i32,
            );
            self.path = find_voxel_path(start, goal, ASTAR_MAX_NODES, world);
        }
    }

    fn steering_direction(&mut self, fallback_target: Vec3) -> Vec3 {
        while let Some(&next_node) = self.path.first() {
            let wp = Vec3::new(
                next_node.x as f32 + 0.5,
                next_node.y as f32,
                next_node.z as f32 + 0.5,
            );
            let d = Vec3::new(wp.x - self.position.x, 0.0, wp.z - self.position.z).length();
            if d < 0.45 {
                self.path.remove(0);
            } else {
                break;
            }
        }

        let target_pt = if let Some(&next_node) = self.path.first() {
            Vec3::new(
                next_node.x as f32 + 0.5,
                next_node.y as f32,
                next_node.z as f32 + 0.5,
            )
        } else {
            fallback_target
        };

        let mut dir = Vec3::new(
            target_pt.x - self.position.x,
            0.0,
            target_pt.z - self.position.z,
        );
        if dir.length_squared() > 1e-4 {
            dir = dir.normalize();
        }
        dir
    }
}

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

    /// Testa acerto de raio (ray vs AABB) para ataque corpo a corpo do jogador
    pub fn raycast_entity(&self, origin: Vec3, dir: Vec3, max_dist: f32) -> Option<(u64, f32)> {
        let mut closest: Option<(u64, f32)> = None;
        for ent in &self.entities {
            if let Some(t) = intersect_ray_aabb(origin, dir, ent.aabb(), max_dist) {
                if closest.map_or(true, |(_, best_t)| t < best_t) {
                    closest = Some((ent.id, t));
                }
            }
        }
        closest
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
                self.try_spawn_near(p_pos, world);
            }
        }

        for ent in &mut self.entities {
            ent.update(dt, player, world, events);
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

    fn try_spawn_near(&mut self, center: Vec3, world: &impl WorldAccess) {
        self.seed = self
            .seed
            .wrapping_mul(6364136223846793005)
            .wrapping_add(1442695040888963407);
        let angle = ((self.seed >> 40) as f32 / (1u64 << 24) as f32) * std::f32::consts::TAU;
        let dist = 16.0 + ((self.seed >> 24) & 0xF) as f32;

        let sx = (center.x + angle.cos() * dist).floor() as i32;
        let sz = (center.z + angle.sin() * dist).floor() as i32;
        let base_y = center.y.floor() as i32;

        for dy in (-8..=12).rev() {
            let feet = IVec3::new(sx, base_y + dy, sz);
            if is_walkable_stand(feet, world) {
                let kind = match (self.seed >> 16) % 3 {
                    0 => MobKind::Pig,
                    1 => MobKind::Sheep,
                    _ => MobKind::Zombie,
                };
                self.spawn(
                    kind,
                    Vec3::new(sx as f32 + 0.5, feet.y as f32, sz as f32 + 0.5),
                );
                break;
            }
        }
    }
}

fn intersect_ray_aabb(origin: Vec3, dir: Vec3, aabb: Aabb, max_dist: f32) -> Option<f32> {
    let mut tmin = 0.0_f32;
    let mut tmax = max_dist;

    for axis in 0..3 {
        let inv_d = if dir[axis].abs() > 1e-6 {
            1.0 / dir[axis]
        } else {
            1e6
        };
        let mut t0 = (aabb.min[axis] - origin[axis]) * inv_d;
        let mut t1 = (aabb.max[axis] - origin[axis]) * inv_d;
        if inv_d < 0.0 {
            std::mem::swap(&mut t0, &mut t1);
        }
        tmin = tmin.max(t0);
        tmax = tmax.min(t1);
        if tmax < tmin {
            return None;
        }
    }
    Some(tmin)
}
