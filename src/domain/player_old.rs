/*use super::events::{EventBus, GameEvent};
use super::health::{DamageSource, Health};
use super::inventory::{FoodType, Inventory, ItemCategory};
use super::physics::Aabb;
use super::ports::{InputState, WorldAccess};
use glam::{Mat4, Vec3};

const WALK_SPEED: f32 = 4.317;
const SPRINT_SPEED: f32 = 5.612;
const SNEAK_SPEED: f32 = 1.3;
const GRAVITY: f32 = 28.0;
const JUMP_VELOCITY: f32 = 8.4;

const PLAYER_WIDTH: f32 = 0.6;
const STAND_HEIGHT: f32 = 1.8;
const SNEAK_HEIGHT: f32 = 1.5;
const STAND_EYE_HEIGHT: f32 = 1.62;
const SNEAK_EYE_HEIGHT: f32 = 1.27;

pub const MAX_HEALTH: f32 = 20.0;
pub const MAX_HUNGER: f32 = 20.0;
pub const EAT_DURATION: f32 = 1.2;

pub struct Player {
    pub position: Vec3,
    pub velocity: Vec3,
    pub yaw: f32,
    pub pitch: f32,
    pub on_ground: bool,
    pub is_sneaking: bool,
    pub is_sprinting: bool,
    current_eye_height: f32,

    // Composição de Vida & Sobrevivência (Fase 4)
    pub health: Health,
    pub hunger: f32,
    pub saturation: f32,
    pub exhaustion: f32,
    pub fall_distance: f32,
    pub eat_timer: f32,
    pub is_eating: bool,

    // Temporizadores internos de ticks periódicos
    regen_timer: f32,
    starve_timer: f32,
    void_timer: f32,
    block_damage_timer: f32,
}

impl Player {
    pub fn new(spawn_pos: Vec3) -> Self {
        Self {
            position: spawn_pos,
            velocity: Vec3::ZERO,
            yaw: -90.0_f32.to_radians(),
            pitch: 0.0,
            on_ground: false,
            is_sneaking: false,
            is_sprinting: false,
            current_eye_height: STAND_EYE_HEIGHT,
            health: Health::new(MAX_HEALTH),
            hunger: MAX_HUNGER,
            saturation: 5.0,
            exhaustion: 0.0,
            fall_distance: 0.0,
            eat_timer: 0.0,
            is_eating: false,
            regen_timer: 0.0,
            starve_timer: 0.0,
            void_timer: 0.0,
            block_damage_timer: 0.0,
        }
    }

    pub fn update(
        &mut self,
        dt: f32,
        input: &InputState,
        world: &impl WorldAccess,
        inventory: &mut Inventory,
        events: &mut EventBus,
    ) {
        self.health.tick(dt);

        let sensitivity = 0.0022;
        self.yaw += input.mouse_delta_x * sensitivity;
        self.pitch = (self.pitch - input.mouse_delta_y * sensitivity)
            .clamp(-89.9_f32.to_radians(), 89.9_f32.to_radians());

        // Só permite correr se tiver mais de 6.0 de fome (3 pernis), como no Minecraft
        self.is_sneaking = input.sneak;
        if input.sprint && input.forward > 0.0 && !self.is_sneaking && self.hunger > 6.0 {
            self.is_sprinting = true;
        } else if input.forward <= 0.0 || self.is_sneaking || self.hunger <= 6.0 {
            self.is_sprinting = false;
        }

        // Enquanto come, a velocidade de movimento reduz drasticamente (como no Minecraft)
        let mut target_speed = if self.is_sneaking {
            SNEAK_SPEED
        } else if self.is_sprinting {
            SPRINT_SPEED
        } else {
            WALK_SPEED
        };
        if self.is_eating {
            target_speed *= 0.35;
        }

        let forward_dir = Vec3::new(self.yaw.cos(), 0.0, self.yaw.sin()).normalize();
        let right_dir = Vec3::new(-forward_dir.z, 0.0, forward_dir.x);

        let mut wish_dir = forward_dir * input.forward + right_dir * input.right;
        if wish_dir.length_squared() > 0.0 {
            wish_dir = wish_dir.normalize();
        }

        let accel = if self.on_ground { 50.0 } else { 12.0 };
        let target_vel_x = wish_dir.x * target_speed;
        let target_vel_z = wish_dir.z * target_speed;

        self.velocity.x += (target_vel_x - self.velocity.x) * (accel * dt).min(1.0);
        self.velocity.z += (target_vel_z - self.velocity.z) * (accel * dt).min(1.0);

        // Exaustão por movimento horizontal (sprint consome mais)
        let horiz_speed = Vec3::new(self.velocity.x, 0.0, self.velocity.z).length();
        if horiz_speed > 0.2 && self.on_ground {
            if self.is_sprinting {
                self.exhaustion += horiz_speed * dt * 0.14;
            } else {
                self.exhaustion += horiz_speed * dt * 0.015;
            }
        }

        // Pulo e Gravidade
        if input.jump && self.on_ground {
            self.velocity.y = JUMP_VELOCITY;
            self.on_ground = false;
            self.exhaustion += if self.is_sprinting { 0.25 } else { 0.08 };
        }

        self.velocity.y -= GRAVITY * dt;

        let hitbox_height = if self.is_sneaking {
            SNEAK_HEIGHT
        } else {
            STAND_HEIGHT
        };

        let mut dx = self.velocity.x * dt;
        let mut dy = self.velocity.y * dt;
        let mut dz = self.velocity.z * dt;

        // Prevenção de queda na borda ao agachar
        if self.is_sneaking && self.on_ground {
            let step = 0.05_f32;
            while dx != 0.0 && !self.has_support_at(self.position + Vec3::new(dx, 0.0, 0.0), world)
            {
                if dx.abs() <= step {
                    dx = 0.0;
                } else {
                    dx -= dx.signum() * step;
                }
            }
            while dz != 0.0 && !self.has_support_at(self.position + Vec3::new(dx, 0.0, dz), world) {
                if dz.abs() <= step {
                    dz = 0.0;
                } else {
                    dz -= dz.signum() * step;
                }
            }
        }

        let was_on_ground = self.on_ground;
        let prev_y = self.position.y;

        // Resolução de colisão separada por eixo (Y -> X -> Z)
        self.position.y += dy;
        if Aabb::from_feet(self.position, PLAYER_WIDTH, hitbox_height).intersects_world(world) {
            self.position.y -= dy;
            if dy < 0.0 {
                self.on_ground = true;
                self.velocity.y = 0.0;
            } else {
                self.velocity.y = 0.0;
            }
        } else if dy.abs() > 1e-4 {
            self.on_ground = false;
        }

        // Acumula distância de queda ou aplica dano ao tocar o chão
        if !self.on_ground && self.position.y < prev_y {
            self.fall_distance += prev_y - self.position.y;
        } else if self.on_ground && !was_on_ground {
            if self.fall_distance > 3.0 {
                let dmg = (self.fall_distance - 3.0).floor();
                if dmg >= 1.0 {
                    self.apply_damage(dmg, DamageSource::Fall, events);
                }
            }
            self.fall_distance = 0.0;
        } else if self.on_ground {
            self.fall_distance = 0.0;
        }

        self.position.x += dx;
        if Aabb::from_feet(self.position, PLAYER_WIDTH, hitbox_height).intersects_world(world) {
            self.position.x -= dx;
            self.velocity.x = 0.0;
        }

        self.position.z += dz;
        if Aabb::from_feet(self.position, PLAYER_WIDTH, hitbox_height).intersects_world(world) {
            self.position.z -= dz;
            self.velocity.z = 0.0;
        }

        // Interpolação suave da altura dos olhos
        let target_eye = if self.is_sneaking {
            SNEAK_EYE_HEIGHT
        } else {
            STAND_EYE_HEIGHT
        };
        self.current_eye_height += (target_eye - self.current_eye_height) * (15.0 * dt).min(1.0);

        // Atualiza sistemas de sobrevivência
        self.update_hunger_and_health(dt, events);
        self.update_environmental_damage(dt, hitbox_height, world, events);
        self.update_eating(dt, input.secondary_held, inventory, events);
    }

    fn apply_damage(&mut self, amount: f32, source: DamageSource, events: &mut EventBus) {
        let applied = self.health.damage(amount, source);
        if applied > 0.0 {
            events.emit(GameEvent::PlayerDamaged {
                amount: applied,
                source,
                remaining_health: self.health.current,
            });
            if self.health.is_dead() {
                events.emit(GameEvent::PlayerDied { source });
            }
        }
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

    /// Restaura o estado completo do jogador ao renascer após o Game Over:
    /// redefine física, postura, câmera, status de sobrevivência, todos os
    /// temporizadores internos residuais e esvazia o inventário (perda de itens ao morrer).
    pub fn respawn(&mut self, spawn_pos: Vec3, inventory: &mut Inventory) {
        self.position = spawn_pos;
        self.velocity = Vec3::ZERO;
        self.yaw = -90.0_f32.to_radians();
        self.pitch = 0.0;
        self.on_ground = false;
        self.is_sneaking = false;
        self.is_sprinting = false;
        self.current_eye_height = STAND_EYE_HEIGHT;

        self.fall_distance = 0.0;
        self.health.reset();
        self.hunger = MAX_HUNGER;
        self.saturation = 5.0;
        self.exhaustion = 0.0;
        self.is_eating = false;
        self.eat_timer = 0.0;

        self.regen_timer = 0.0;
        self.starve_timer = 0.0;
        self.void_timer = 0.0;
        self.block_damage_timer = 0.0;

        *inventory = Inventory::new();
    }

    fn has_support_at(&self, pos: Vec3, world: &impl WorldAccess) -> bool {
        let probe = Aabb::from_feet(pos - Vec3::new(0.0, 0.05, 0.0), PLAYER_WIDTH, 0.1);
        probe.intersects_world(world)
    }

    pub fn eye_position(&self) -> Vec3 {
        self.position + Vec3::new(0.0, self.current_eye_height, 0.0)
    }

    pub fn look_direction(&self) -> Vec3 {
        Vec3::new(
            self.yaw.cos() * self.pitch.cos(),
            self.pitch.sin(),
            self.yaw.sin() * self.pitch.cos(),
        )
        .normalize()
    }

    pub fn current_aabb(&self) -> Aabb {
        let height = if self.is_sneaking {
            SNEAK_HEIGHT
        } else {
            STAND_HEIGHT
        };
        Aabb::from_feet(self.position, PLAYER_WIDTH, height)
    }

    pub fn view_matrix(&self) -> Mat4 {
        Mat4::look_to_rh(self.eye_position(), self.look_direction(), Vec3::Y)
    }

    pub fn apply_external_damage(
        &mut self,
        amount: f32,
        source: DamageSource,
        events: &mut EventBus,
    ) -> bool {
        let applied = self.health.damage(amount, source);
        if applied > 0.0 {
            events.emit(GameEvent::PlayerDamaged {
                amount: applied,
                source,
                remaining_health: self.health.current,
            });
            if self.health.is_dead() {
                events.emit(GameEvent::PlayerDied { source });
            }
            return true;
        }
        false
    }
}
*/
