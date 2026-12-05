mod movement;
mod survival;

use super::events::{EventBus, GameEvent};
use super::health::{DamageSource, Health};
use super::inventory::Inventory;
use super::physics::Aabb;
use super::ports::{InputState, WorldAccess};
use glam::{Mat4, Vec3};

pub(super) const PLAYER_WIDTH: f32 = 0.6;
pub(super) const STAND_HEIGHT: f32 = 1.8;
pub(super) const SNEAK_HEIGHT: f32 = 1.5;
pub(super) const STAND_EYE_HEIGHT: f32 = 1.62;
pub(super) const SNEAK_EYE_HEIGHT: f32 = 1.27;

pub const MAX_HEALTH: f32 = 20.0;
pub const MAX_HUNGER: f32 = 20.0;
pub const EAT_DURATION: f32 = 1.2;

pub struct Player {
    pub position: Vec3,
    pub velocity: Vec3,
    pub yaw: f32,
    pub pitch: f32,
    pub on_ground: bool,
    pub is_sneaking: bool,
    pub is_sprinting: bool,
    pub(super) current_eye_height: f32,

    // Composição de Vida & Sobrevivência (Fase 4)
    pub health: Health,
    pub hunger: f32,
    pub saturation: f32,
    pub exhaustion: f32,
    pub fall_distance: f32,
    pub eat_timer: f32,
    pub is_eating: bool,

    // Temporizadores internos de ticks periódicos
    pub(super) regen_timer: f32,
    pub(super) starve_timer: f32,
    pub(super) void_timer: f32,
    pub(super) block_damage_timer: f32,
}

impl Player {
    pub fn new(spawn_pos: Vec3) -> Self {
        Self {
            position: spawn_pos,
            velocity: Vec3::ZERO,
            yaw: -90.0_f32.to_radians(),
            pitch: 0.0,
            on_ground: false,
            is_sneaking: false,
            is_sprinting: false,
            current_eye_height: STAND_EYE_HEIGHT,
            health: Health::new(MAX_HEALTH),
            hunger: MAX_HUNGER,
            saturation: 5.0,
            exhaustion: 0.0,
            fall_distance: 0.0,
            eat_timer: 0.0,
            is_eating: false,
            regen_timer: 0.0,
            starve_timer: 0.0,
            void_timer: 0.0,
            block_damage_timer: 0.0,
        }
    }

    pub fn update(
        &mut self,
        dt: f32,
        input: &InputState,
        world: &impl WorldAccess,
        inventory: &mut Inventory,
        events: &mut EventBus,
    ) {
        self.health.tick(dt);

        let hitbox_height = self.step_movement(dt, input, world, events);
        self.step_survival(
            dt,
            hitbox_height,
            input.secondary_held,
            world,
            inventory,
            events,
        );
    }

    pub fn apply_damage(
        &mut self,
        amount: f32,
        source: DamageSource,
        events: &mut EventBus,
    ) -> bool {
        let applied = self.health.damage(amount, source);
        if applied > 0.0 {
            events.emit(GameEvent::PlayerDamaged {
                amount: applied,
                source,
                remaining_health: self.health.current,
            });
            if self.health.is_dead() {
                events.emit(GameEvent::PlayerDied { source });
            }
            return true;
        }
        false
    }

    /// Restaura o estado completo do jogador ao renascer após o Game Over:
    /// redefine física, postura, câmera, status de sobrevivência, todos os
    /// temporizadores internos residuais e esvazia o inventário (perda de itens ao morrer).
    pub fn respawn(&mut self, spawn_pos: Vec3, inventory: &mut Inventory) {
        self.position = spawn_pos;
        self.velocity = Vec3::ZERO;
        self.yaw = -90.0_f32.to_radians();
        self.pitch = 0.0;
        self.on_ground = false;
        self.is_sneaking = false;
        self.is_sprinting = false;
        self.current_eye_height = STAND_EYE_HEIGHT;

        self.fall_distance = 0.0;
        self.health.reset();
        self.hunger = MAX_HUNGER;
        self.saturation = 5.0;
        self.exhaustion = 0.0;
        self.is_eating = false;
        self.eat_timer = 0.0;

        self.regen_timer = 0.0;
        self.starve_timer = 0.0;
        self.void_timer = 0.0;
        self.block_damage_timer = 0.0;

        *inventory = Inventory::new();
    }

    pub fn eye_position(&self) -> Vec3 {
        self.position + Vec3::new(0.0, self.current_eye_height, 0.0)
    }

    pub fn look_direction(&self) -> Vec3 {
        Vec3::new(
            self.yaw.cos() * self.pitch.cos(),
            self.pitch.sin(),
            self.yaw.sin() * self.pitch.cos(),
        )
        .normalize()
    }

    pub fn current_aabb(&self) -> Aabb {
        let height = if self.is_sneaking {
            SNEAK_HEIGHT
        } else {
            STAND_HEIGHT
        };
        Aabb::from_feet(self.position, PLAYER_WIDTH, height)
    }

    pub fn view_matrix(&self) -> Mat4 {
        Mat4::look_to_rh(self.eye_position(), self.look_direction(), Vec3::Y)
    }
}
