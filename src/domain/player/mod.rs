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

pub const THIRD_PERSON_DISTANCE: f32 = 4.2;
pub const THIRD_PERSON_MIN_DISTANCE: f32 = 0.45;
pub const THIRD_PERSON_PIVOT_OFFSET: f32 = 0.12;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CameraMode {
    FirstPerson,
    ThirdPerson,
}

pub struct Player {
    pub position: Vec3,
    pub velocity: Vec3,
    /// Yaw da câmera / direção de visão (em radianos).
    pub yaw: f32,
    /// Pitch da câmera / direção de visão (em radianos).
    pub pitch: f32,
    /// Yaw independente do corpo do jogador (usado no modelo 3D e na 3ª pessoa moderna).
    pub body_yaw: f32,
    pub camera_mode: CameraMode,
    pub camera_distance: f32,
    pub on_ground: bool,
    pub is_sneaking: bool,
    pub is_sprinting: bool,
    pub(super) current_eye_height: f32,

    // Estado de animação do modelo 3D
    pub walk_anim_phase: f32,
    pub walk_anim_amount: f32,
    pub arm_swing_timer: f32,
    pub anim_time: f32,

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
        let initial_yaw = -90.0_f32.to_radians();
        Self {
            position: spawn_pos,
            velocity: Vec3::ZERO,
            yaw: initial_yaw,
            pitch: 0.0,
            body_yaw: initial_yaw,
            camera_mode: CameraMode::FirstPerson,
            camera_distance: THIRD_PERSON_DISTANCE,
            on_ground: false,
            is_sneaking: false,
            is_sprinting: false,
            current_eye_height: STAND_EYE_HEIGHT,
            walk_anim_phase: 0.0,
            walk_anim_amount: 0.0,
            arm_swing_timer: 0.0,
            anim_time: 0.0,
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
        let initial_yaw = -90.0_f32.to_radians();
        self.position = spawn_pos;
        self.velocity = Vec3::ZERO;
        self.yaw = initial_yaw;
        self.pitch = 0.0;
        self.body_yaw = initial_yaw;
        self.camera_mode = CameraMode::FirstPerson;
        self.camera_distance = THIRD_PERSON_DISTANCE;
        self.on_ground = false;
        self.is_sneaking = false;
        self.is_sprinting = false;
        self.current_eye_height = STAND_EYE_HEIGHT;
        self.walk_anim_phase = 0.0;
        self.walk_anim_amount = 0.0;
        self.arm_swing_timer = 0.0;
        self.anim_time = 0.0;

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

    pub fn toggle_camera_mode(&mut self) {
        match self.camera_mode {
            CameraMode::FirstPerson => {
                self.camera_mode = CameraMode::ThirdPerson;
                self.body_yaw = self.yaw;
                self.camera_distance = THIRD_PERSON_DISTANCE;
                self.pitch = self
                    .pitch
                    .clamp(-80.0_f32.to_radians(), 80.0_f32.to_radians());
            }
            CameraMode::ThirdPerson => {
                self.camera_mode = CameraMode::FirstPerson;
                self.body_yaw = self.yaw;
            }
        }
    }

    #[inline]
    pub fn trigger_arm_swing(&mut self) {
        self.arm_swing_timer = 0.24;
    }

    #[inline]
    pub fn eye_position(&self) -> Vec3 {
        self.position + Vec3::new(0.0, self.current_eye_height, 0.0)
    }

    #[inline]
    pub fn third_person_pivot(&self) -> Vec3 {
        self.position
            + Vec3::new(
                0.0,
                (self.current_eye_height - THIRD_PERSON_PIVOT_OFFSET).max(0.8),
                0.0,
            )
    }

    #[inline]
    pub fn third_person_camera_pos(&self) -> Vec3 {
        self.third_person_pivot() - self.look_direction() * self.camera_distance
    }

    #[inline]
    pub fn raycast_origin(&self) -> Vec3 {
        match self.camera_mode {
            CameraMode::FirstPerson => self.eye_position(),
            CameraMode::ThirdPerson => self.third_person_pivot(),
        }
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
        match self.camera_mode {
            CameraMode::FirstPerson => {
                Mat4::look_to_rh(self.eye_position(), self.look_direction(), Vec3::Y)
            }
            CameraMode::ThirdPerson => {
                Mat4::look_to_rh(self.third_person_camera_pos(), self.look_direction(), Vec3::Y)
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::block::BlockId;

    struct FlatFloorWorld {
        wall_at_z: Option<i32>,
    }

    impl WorldAccess for FlatFloorWorld {
        fn get_block(&self, _wx: i32, wy: i32, wz: i32) -> BlockId {
            if wy < 0 {
                return BlockId::Stone;
            }
            if let Some(z) = self.wall_at_z {
                if wz == z && wy >= 0 && wy <= 4 {
                    return BlockId::Stone;
                }
            }
            BlockId::Air
        }

        fn set_block(&mut self, _wx: i32, _wy: i32, _wz: i32, _block: BlockId) -> bool {
            false
        }

        fn get_sky_light(&self, _wx: i32, _wy: i32, _wz: i32) -> u8 {
            15
        }
    }

    #[test]
    fn third_person_orbit_does_not_rotate_stationary_body() {
        let mut player = Player::new(Vec3::new(0.0, 0.0, 0.0));
        player.on_ground = true;
        player.toggle_camera_mode();
        assert_eq!(player.camera_mode, CameraMode::ThirdPerson);

        let initial_body_yaw = player.body_yaw;
        let world = FlatFloorWorld { wall_at_z: None };
        let mut inv = Inventory::new();
        let mut events = EventBus::new();

        let orbit_input = InputState {
            mouse_delta_x: 200.0,
            mouse_delta_y: -50.0,
            ..Default::default()
        };
        player.update(0.016, &orbit_input, &world, &mut inv, &mut events);

        assert!(
            (player.yaw - initial_body_yaw).abs() > 0.3,
            "Câmera deve orbitar ao mover o mouse"
        );
        assert!(
            (player.body_yaw - initial_body_yaw).abs() < 1e-6,
            "Corpo do jogador deve permanecer independente ao orbitar parado"
        );
    }

    #[test]
    fn third_person_body_turns_toward_movement_direction() {
        let mut player = Player::new(Vec3::new(0.0, 0.0, 0.0));
        player.on_ground = true;
        player.yaw = 0.0; // Câmera olhando para +X
        player.toggle_camera_mode();

        let world = FlatFloorWorld { wall_at_z: None };
        let mut inv = Inventory::new();
        let mut events = EventBus::new();

        // Pressionar S (para trás) faz o personagem girar para -X (em direção à câmera)
        let move_back = InputState {
            forward: -1.0,
            ..Default::default()
        };
        for _ in 0..30 {
            player.update(0.016, &move_back, &world, &mut inv, &mut events);
        }

        let facing = Vec3::new(player.body_yaw.cos(), 0.0, player.body_yaw.sin());
        assert!(
            facing.x < -0.9,
            "Personagem deve girar para a direção de movimento (-X), obteve {:?}",
            facing
        );
    }

    #[test]
    fn third_person_camera_avoids_solid_wall_clipping() {
        let mut player = Player::new(Vec3::new(0.5, 0.0, 0.5));
        player.on_ground = true;
        player.yaw = -90.0_f32.to_radians(); // Olhando para -Z, câmera fica atrás em +Z
        player.toggle_camera_mode();

        let world = FlatFloorWorld { wall_at_z: Some(2) };
        let mut inv = Inventory::new();
        let mut events = EventBus::new();

        player.update(0.016, &InputState::default(), &world, &mut inv, &mut events);
        assert!(
            player.camera_distance < THIRD_PERSON_DISTANCE,
            "Distância orbital deve retrair diante de parede sólida, obteve {}",
            player.camera_distance
        );
        assert!(player.third_person_camera_pos().z < 2.0);
    }
}
