use super::super::events::{EventBus, GameEvent};
use super::super::health::DamageSource;
use super::super::inventory::{FoodType, Inventory, ItemCategory};
use super::super::physics::Aabb;
use super::super::ports::WorldAccess;
use super::{Player, EAT_DURATION, MAX_HUNGER, PLAYER_WIDTH};

impl Player {
    pub(super) fn step_survival(
        &mut self,
        dt: f32,
        hitbox_height: f32,
        secondary_held: bool,
        world: &impl WorldAccess,
        inventory: &mut Inventory,
        events: &mut EventBus,
    ) {
        self.update_hunger_and_health(dt, events);
        self.update_environmental_damage(dt, hitbox_height, world, events);
        self.update_eating(dt, secondary_held, inventory, events);
    }

    fn update_hunger_and_health(&mut self, dt: f32, events: &mut EventBus) {
        // Drena exaustão -> saturação -> fome
        while self.exhaustion >= 4.0 {
            self.exhaustion -= 4.0;
            if self.saturation > 0.0 {
                self.saturation = (self.saturation - 1.0).max(0.0);
            } else if self.hunger > 0.0 {
                self.hunger = (self.hunger - 1.0).max(0.0);
            }
        }

        // Regeneração natural quando fome >= 18.0 (9 pernis)
        if self.hunger >= 18.0 && self.health.current < self.health.max && !self.health.is_dead() {
            self.regen_timer += dt;
            if self.regen_timer >= 2.5 {
                self.regen_timer = 0.0;
                let healed = self.health.heal(1.0);
                if healed > 0.0 {
                    self.exhaustion += 3.0;
                    events.emit(GameEvent::PlayerHealed {
                        amount: healed,
                        remaining_health: self.health.current,
                    });
                }
            }
        } else {
            self.regen_timer = 0.0;
        }

        // Dano por fome (inanição) quando hunger == 0.0 até restar 1.0 de vida (meio coração)
        if self.hunger <= 0.0 && self.health.current > 1.0 {
            self.starve_timer += dt;
            if self.starve_timer >= 3.0 {
                self.starve_timer = 0.0;
                let max_starve_dmg = (self.health.current - 1.0).min(1.0);
                if max_starve_dmg > 0.0 {
                    self.apply_damage(max_starve_dmg, DamageSource::Starvation, events);
                }
            }
        } else {
            self.starve_timer = 0.0;
        }
    }

    fn update_environmental_damage(
        &mut self,
        dt: f32,
        hitbox_height: f32,
        world: &impl WorldAccess,
        events: &mut EventBus,
    ) {
        // 1. Dano de Void (abaixo de Y = -8.0)
        if self.position.y < -8.0 {
            self.void_timer += dt;
            if self.void_timer >= 0.5 {
                self.void_timer = 0.0;
                self.apply_damage(4.0, DamageSource::Void, events);
            }
        } else {
            self.void_timer = 0.0;
        }

        // 2. Dano de contato com blocos nocivos (ex: Cacto) usando margem de 0.04 ao redor do AABB
        let aabb = Aabb::from_feet(self.position, PLAYER_WIDTH, hitbox_height);
        let min_x = (aabb.min.x - 0.04).floor() as i32;
        let max_x = (aabb.max.x + 0.04).floor() as i32;
        let min_y = (aabb.min.y - 0.04).floor() as i32;
        let max_y = (aabb.max.y + 0.04).floor() as i32;
        let min_z = (aabb.min.z - 0.04).floor() as i32;
        let max_z = (aabb.max.z + 0.04).floor() as i32;

        let mut max_contact_dmg = 0.0_f32;
        let mut interval = 0.5_f32;

        for y in min_y..=max_y {
            for z in min_z..=max_z {
                for x in min_x..=max_x {
                    let props = world.get_block(x, y, z).properties();
                    if props.contact_damage > max_contact_dmg {
                        max_contact_dmg = props.contact_damage;
                        interval = props.damage_interval.max(0.1);
                    }
                }
            }
        }

        if max_contact_dmg > 0.0 {
            self.block_damage_timer += dt;
            if self.block_damage_timer >= interval {
                self.block_damage_timer = 0.0;
                self.apply_damage(max_contact_dmg, DamageSource::BlockContact, events);
            }
        } else {
            self.block_damage_timer = 0.5; // Aplica dano imediatamente no primeiro toque
        }
    }

    fn update_eating(
        &mut self,
        dt: f32,
        secondary_held: bool,
        inventory: &mut Inventory,
        events: &mut EventBus,
    ) {
        let can_eat = if let Some(stack) = inventory.selected_stack() {
            stack.item.category() == ItemCategory::Food && self.hunger < MAX_HUNGER
        } else {
            false
        };

        if secondary_held && can_eat {
            self.is_eating = true;
            self.eat_timer += dt;
            if self.eat_timer >= EAT_DURATION {
                self.eat_timer = 0.0;
                self.is_eating = false;
                if let Some(consumed) = inventory.consume_selected_one() {
                    if let Some(food) = consumed.as_food() {
                        self.eat(food, events);
                    }
                }
            }
        } else {
            self.is_eating = false;
            self.eat_timer = 0.0;
        }
    }

    pub fn eat(&mut self, food: FoodType, events: &mut EventBus) {
        let prev_hunger = self.hunger;
        self.hunger = (self.hunger + food.hunger_restore()).min(MAX_HUNGER);
        self.saturation = (self.saturation + food.saturation_restore()).min(self.hunger);
        events.emit(GameEvent::PlayerAteFood {
            food,
            hunger_restored: self.hunger - prev_hunger,
        });
    }

    pub fn eat_progress(&self) -> f32 {
        if self.is_eating {
            (self.eat_timer / EAT_DURATION).clamp(0.0, 1.0)
        } else {
            0.0
        }
    }
}
