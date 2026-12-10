// src/domain/entity/mod.rs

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
    Wander { target: glam::Vec3, timer: f32 },
    Flee { away_dir: glam::Vec3, timer: f32 },
    Chase,
}
