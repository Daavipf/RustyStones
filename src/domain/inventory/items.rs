use serde::{Deserialize, Serialize};

use crate::domain::block::BlockId;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ItemCategory {
    Block,
    Food,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum FoodType {
    Apple,
    CookedBeef,
}

impl FoodType {
    #[inline]
    pub fn name(self) -> &'static str {
        match self {
            FoodType::Apple => "Maca",
            FoodType::CookedBeef => "Carne Assada",
        }
    }

    #[inline]
    pub fn hunger_restore(self) -> f32 {
        match self {
            FoodType::Apple => 4.0,      // 2 pernis
            FoodType::CookedBeef => 8.0, // 4 pernis
        }
    }

    #[inline]
    pub fn saturation_restore(self) -> f32 {
        match self {
            FoodType::Apple => 2.4,
            FoodType::CookedBeef => 12.8,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ItemId {
    Block(BlockId),
    Food(FoodType),
}

impl ItemId {
    #[inline]
    pub fn category(self) -> ItemCategory {
        match self {
            ItemId::Block(_) => ItemCategory::Block,
            ItemId::Food(_) => ItemCategory::Food,
        }
    }

    #[inline]
    pub fn as_block(self) -> Option<BlockId> {
        match self {
            ItemId::Block(b) => Some(b),
            _ => None,
        }
    }

    #[inline]
    pub fn as_food(self) -> Option<FoodType> {
        match self {
            ItemId::Food(f) => Some(f),
            _ => None,
        }
    }

    #[inline]
    pub fn name(self) -> &'static str {
        match self {
            ItemId::Block(b) => b.name(),
            ItemId::Food(f) => f.name(),
        }
    }

    #[inline]
    pub fn attack_damage(self) -> f32 {
        match self {
            ItemId::Block(BlockId::Cactus) => 3.0, // Bônus espinhoso ao bater segurando cacto
            ItemId::Block(_) => 2.0,
            ItemId::Food(_) => 1.5,
        }
    }
}
