// src/components/mobs.rs
use crate::domain::entity::{MobKind, MobState};
use glam::{IVec3, Vec3};

/// Cérebro e máquina de estados da IA do mob.
#[derive(Debug, Clone, Copy)]
pub struct MobBrain {
    pub kind: MobKind,
    pub state: MobState,
    pub attack_cooldown: f32,
    pub rng_state: u64,
}

impl MobBrain {
    pub fn new(kind: MobKind, seed: u64, entity_index: u32) -> Self {
        Self {
            kind,
            state: MobState::Idle { timer: 1.5 },
            attack_cooldown: 0.0,
            rng_state: seed ^ ((entity_index as u64).wrapping_mul(0x9E3779B97F4A7C15)),
        }
    }

    #[inline]
    pub fn next_rand_f32(&mut self) -> f32 {
        self.rng_state = self
            .rng_state
            .wrapping_mul(6364136223846793005)
            .wrapping_add(1442695040888963407);
        ((self.rng_state >> 40) as f32) / (1u64 << 24) as f32
    }
}

/// Caminho de navegação A* com buffer fixo na stack (zero alocações no heap por entidade).
#[derive(Debug, Clone, Copy)]
pub struct NavPath {
    pub waypoints: [IVec3; 16],
    pub len: u8,
    pub cursor: u8,
    pub recalc_timer: f32,
}

impl NavPath {
    #[inline]
    pub const fn new(initial_timer: f32) -> Self {
        Self {
            waypoints: [IVec3::ZERO; 16],
            len: 0,
            cursor: 0,
            recalc_timer: initial_timer,
        }
    }

    #[inline]
    pub fn clear(&mut self) {
        self.len = 0;
        self.cursor = 0;
    }

    #[inline]
    pub fn current(&self) -> Option<IVec3> {
        if self.cursor < self.len {
            Some(self.waypoints[self.cursor as usize])
        } else {
            None
        }
    }

    #[inline]
    pub fn advance(&mut self) {
        if self.cursor < self.len {
            self.cursor += 1;
        }
    }

    pub fn set_from_slice(&mut self, nodes: &[IVec3]) {
        let count = nodes.len().min(16);
        self.waypoints[..count].copy_from_slice(&nodes[..count]);
        self.len = count as u8;
        self.cursor = 0;
    }
}

/// Estado visual de animação de caminhada (compartilhado entre mobs e jogador).
#[derive(Debug, Clone, Copy, Default)]
pub struct WalkAnimation {
    pub phase: f32,
}
