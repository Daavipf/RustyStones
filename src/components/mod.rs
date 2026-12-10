// src/components/mod.rs
pub mod core;
pub mod drops;
pub mod mobs;

pub use core::{Collider, Health, HostileTag, PlayerTag, Transform, Velocity};
pub use drops::{DropComponent, DROP_SIZE};
pub use mobs::{MobBrain, NavPath, WalkAnimation};
