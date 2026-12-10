use crate::items::ItemId;
use crate::math::Vec3;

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
