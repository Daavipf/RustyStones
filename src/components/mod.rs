use crate::ecs::Entity;
use crate::items::ItemId;
use crate::math::Vec3;
use crate::render::SkinId;

#[derive(Copy, Clone, Debug, Default)]
pub struct Transform {
    pub position: Vec3,
    pub yaw: f32,
    pub pitch: f32,
}

#[derive(Copy, Clone, Debug, Default)]
pub struct Velocity {
    pub linear: Vec3,
}

#[derive(Copy, Clone, Debug)]
pub struct Collider {
    pub half_extents: Vec3,
    pub standing_height: f32,
    pub sneaking_height: f32,
    pub on_ground: bool,
    pub sneaking: bool,
}

#[derive(Copy, Clone, Debug)]
pub struct Player {
    pub walk_speed: f32,
    pub sprint_speed: f32,
    pub sneak_speed: f32,
    pub jump_velocity: f32,
    pub gravity: f32,
}

#[derive(Copy, Clone, Debug)]
pub struct DropItem {
    pub item: ItemId,
    pub count: u8,
    pub age: f32,
    pub pickup_delay: f32,
    pub bob_phase: f32,
}

#[derive(Copy, Clone, Eq, PartialEq, Debug)]
pub enum CameraPerspective {
    FirstPerson,
    ThirdPersonBack,
    ThirdPersonFront,
}

impl CameraPerspective {
    pub fn next(self) -> Self {
        match self {
            Self::FirstPerson => Self::ThirdPersonBack,
            Self::ThirdPersonBack => Self::ThirdPersonFront,
            Self::ThirdPersonFront => Self::FirstPerson,
        }
    }
}

#[derive(Copy, Clone, Debug)]
pub struct PlayerCamera {
    pub perspective: CameraPerspective,
    pub current_distance: f32,
    pub target_distance: f32,
    pub eye_offset_standing: f32,
    pub eye_offset_sneaking: f32,
    pub current_eye_height: f32,
    pub sensitivity: f32,
    pub fov_deg: f32,
    pub computed_eye: Vec3,
    pub computed_target: Vec3,
}

impl PlayerCamera {
    pub fn forward(&self, yaw: f32, pitch: f32) -> Vec3 {
        let (sy, cy) = yaw.to_radians().sin_cos();
        let (sp, cp) = pitch.to_radians().sin_cos();
        Vec3::new(cy * cp, sp, sy * cp).normalize()
    }
}

#[derive(Copy, Clone, Debug)]
pub struct Health {
    pub current: f32,
    pub max: f32,
    pub invuln_timer: f32,
    pub hurt_flash: f32,
}

impl Health {
    #[inline]
    pub const fn new(max: f32) -> Self {
        Self {
            current: max,
            max,
            invuln_timer: 0.0,
            hurt_flash: 0.0,
        }
    }

    pub fn tick(&mut self, dt: f32) {
        self.invuln_timer = (self.invuln_timer - dt).max(0.0);
        self.hurt_flash = (self.hurt_flash - dt * 3.5).max(0.0);
    }

    pub fn apply_damage(&mut self, amount: f32) -> bool {
        if self.invuln_timer > 0.0 || amount <= 0.0 || self.current <= 0.0 {
            return false;
        }
        self.current = (self.current - amount).max(0.0);
        self.invuln_timer = 0.45;
        self.hurt_flash = 1.0;
        true
    }

    #[inline]
    pub fn heal(&mut self, amount: f32) {
        self.current = (self.current + amount).min(self.max);
    }

    #[inline]
    pub fn is_dead(&self) -> bool {
        self.current <= 0.0
    }
}

#[derive(Copy, Clone, Debug)]
pub struct Hunger {
    pub food: f32,
    pub max_food: f32,
    pub saturation: f32,
    pub exhaustion: f32,
    pub regen_timer: f32,
    pub starve_timer: f32,
}

impl Default for Hunger {
    fn default() -> Self {
        Self {
            food: 20.0,
            max_food: 20.0,
            saturation: 5.0,
            exhaustion: 0.0,
            regen_timer: 0.0,
            starve_timer: 0.0,
        }
    }
}

impl Hunger {
    #[inline]
    pub fn can_eat(&self) -> bool {
        self.food < self.max_food
    }

    pub fn eat(&mut self, nutrition: f32, saturation_gain: f32) {
        self.food = (self.food + nutrition).min(self.max_food);
        self.saturation = (self.saturation + saturation_gain).min(self.food);
    }

    pub fn add_exhaustion(&mut self, amount: f32) {
        self.exhaustion += amount;
        while self.exhaustion >= 4.0 {
            self.exhaustion -= 4.0;
            if self.saturation > 0.0 {
                self.saturation = (self.saturation - 1.0).max(0.0);
            } else {
                self.food = (self.food - 1.0).max(0.0);
            }
        }
    }
}

#[derive(Copy, Clone, Eq, PartialEq, Debug)]
pub enum MobKind {
    Pig,
    Sheep,
    Zombie,
}

impl MobKind {
    #[inline]
    pub const fn is_hostile(self) -> bool {
        matches!(self, Self::Zombie)
    }

    #[inline]
    pub const fn skin(self) -> SkinId {
        match self {
            Self::Pig => SkinId::Pig,
            Self::Sheep => SkinId::Sheep,
            Self::Zombie => SkinId::Zombie,
        }
    }
}

#[derive(Copy, Clone, Debug)]
pub struct Mob {
    pub kind: MobKind,
    pub move_speed: f32,
    pub jump_velocity: f32,
    pub gravity: f32,
}

#[derive(Clone, Debug)]
pub struct MobAi {
    pub target: Option<Entity>,
    pub path: Vec<[i32; 3]>,
    pub path_index: usize,
    pub repath_timer: f32,
    pub wander_timer: f32,
    pub wander_dir: Vec3,
    pub panic_timer: f32,
}

#[derive(Copy, Clone, Debug)]
pub struct Combat {
    pub attack_damage: f32,
    pub attack_range: f32,
    pub attack_cooldown: f32,
    pub cooldown_timer: f32,
}

#[derive(Copy, Clone, Debug, Default)]
pub struct FallTracker {
    pub peak_y: f32,
    pub was_airborne: bool,
}

#[derive(Copy, Clone, Debug, Default)]
pub struct RiggedPose {
    pub walk_phase: f32,
    pub limb_swing: f32,
    pub swing_progress: f32,
    pub arm_left_x: f32,
    pub arm_right_x: f32,
    pub leg_left_x: f32,
    pub leg_right_x: f32,
}

impl RiggedPose {
    pub fn update(&mut self, dt: f32, horiz_speed: f32, raised_arms: bool) {
        let target_swing = (horiz_speed / 4.5).clamp(0.0, 1.0);
        self.limb_swing += (target_swing - self.limb_swing) * (10.0 * dt).min(1.0);
        if horiz_speed > 0.1 {
            self.walk_phase += horiz_speed * 2.2 * dt;
        }
        self.swing_progress = (self.swing_progress - dt * 4.5).max(0.0);

        let stride = self.walk_phase.sin() * 0.65 * self.limb_swing;
        self.leg_left_x = stride;
        self.leg_right_x = -stride;

        let attack_kick = (self.swing_progress * std::f32::consts::PI).sin() * 1.1;
        if raised_arms {
            // Braços estendidos à frente para Zumbis
            self.arm_left_x = -1.35 + stride * 0.25;
            self.arm_right_x = -1.35 - stride * 0.25 - attack_kick;
        } else {
            self.arm_left_x = -stride * 0.85;
            self.arm_right_x = stride * 0.85 - attack_kick;
        }
    }
}
