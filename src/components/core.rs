// src/components/core.rs

use glam::Vec3; // Ou `use crate::domain::math::Vec3;` caso utilize struct própria

/// Posição e orientação espacial no mundo 3D.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Transform {
    pub position: Vec3,
    pub yaw: f32,
}

impl Transform {
    #[inline]
    pub const fn new(position: Vec3, yaw: f32) -> Self {
        Self { position, yaw }
    }
}

/// Velocidade linear em blocos/segundo.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct Velocity(pub Vec3);

/// Caixa de colisão AABB centrada em XZ e ancorada na base em Y.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Collider {
    pub width: f32,
    pub height: f32,
    pub on_ground: bool,
}

impl Collider {
    #[inline]
    pub const fn new(width: f32, height: f32) -> Self {
        Self {
            width,
            height,
            on_ground: false,
        }
    }
}

/// Pontos de vida e temporizador de invulnerabilidade pós-dano.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Health {
    pub current: f32,
    pub max: f32,
    pub invuln_timer: f32,
}

impl Health {
    #[inline]
    pub const fn new(max: f32) -> Self {
        Self {
            current: max,
            max,
            invuln_timer: 0.0,
        }
    }

    #[inline]
    pub fn is_dead(&self) -> bool {
        self.current <= 0.0
    }
}

/// Tag marcadora para entidades hostis (zumbis, esqueletos, etc.).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct HostileTag;

/// Tag marcadora para a entidade controlada pelo jogador local.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct PlayerTag;
