// src/components/drops.rs
use crate::domain::inventory::ItemId;

pub const DROP_SIZE: f32 = 0.28;

/// Dados específicos de um item dropado no mundo.
/// A posição fica em `Transform` e a velocidade em `Velocity`.
#[derive(Debug, Clone, Copy)]
pub struct DropComponent {
    pub item: ItemId,
    pub count: u8,
    pub age: f32,
    pub spin_angle: f32,
}

impl DropComponent {
    #[inline]
    pub const fn new(item: ItemId, count: u8, initial_spin: f32) -> Self {
        Self {
            item,
            count,
            age: 0.0,
            spin_angle: initial_spin,
        }
    }
}
