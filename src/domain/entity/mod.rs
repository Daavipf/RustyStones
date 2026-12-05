mod ai;
mod physics_step;
mod world;

pub use world::EntityWorld;

use super::events::EventBus;
use super::health::{DamageSource, Health};
use super::physics::Aabb;
use super::player::Player;
use super::ports::WorldAccess;
use glam::{IVec3, Vec3};

const PATH_RECALC_INTERVAL: f32 = 0.25; // 4 Hz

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

    pub(super) path: Vec<IVec3>,
    pub(super) path_timer: f32,
    pub(super) attack_cooldown: f32,
    pub(super) rng_state: u64,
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

    pub(super) fn next_rand_f32(&mut self) -> f32 {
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
        world_time: &super::world_time::WorldTime,
        events: &mut EventBus,
    ) {
        self.health.tick(dt);
        if self.attack_cooldown > 0.0 {
            self.attack_cooldown = (self.attack_cooldown - dt).max(0.0);
        }

        let to_player = player.position - self.position;
        let dist_to_player = to_player.length();

        // 1. Máquina de estados e navegação sensível à luz/horário
        let (wish_dir, speed_mult) =
            self.step_ai(dt, player.position, dist_to_player, world, world_time);

        // 2. Integração de movimento, gravidade, colisão AABB e pulo de degrau
        self.step_physics(dt, wish_dir, speed_mult, world);

        // 3. Ataque corpo a corpo de mobs agressivos
        self.try_melee_attack(player, to_player, dist_to_player, events);
    }
}
