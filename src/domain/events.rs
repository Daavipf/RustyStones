use super::health::DamageSource;
use super::inventory::FoodType;

#[derive(Debug, Clone, Copy)]
pub enum GameEvent {
    PlayerDamaged {
        amount: f32,
        source: DamageSource,
        remaining_health: f32,
    },
    PlayerHealed {
        amount: f32,
        remaining_health: f32,
    },
    PlayerAteFood {
        food: FoodType,
        hunger_restored: f32,
    },
    PlayerDied {
        source: DamageSource,
    },
}

/// Coletor leve de eventos (Observer pattern sem overhead de dynamic dispatch no hot-path)
#[derive(Debug, Default)]
pub struct EventBus {
    queue: Vec<GameEvent>,
}

impl EventBus {
    pub fn new() -> Self {
        Self {
            queue: Vec::with_capacity(16),
        }
    }

    #[inline]
    pub fn emit(&mut self, event: GameEvent) {
        self.queue.push(event);
    }

    pub fn drain(&mut self) -> std::vec::Drain<'_, GameEvent> {
        self.queue.drain(..)
    }
}
