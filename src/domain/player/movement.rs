use super::super::events::EventBus;
use super::super::health::DamageSource;
use super::super::physics::Aabb;
use super::super::ports::{InputState, WorldAccess};
use super::super::raycast::raycast_voxel;
use super::{
    CameraMode, Player, PLAYER_WIDTH, SNEAK_EYE_HEIGHT, SNEAK_HEIGHT, STAND_EYE_HEIGHT,
    STAND_HEIGHT, THIRD_PERSON_DISTANCE, THIRD_PERSON_MIN_DISTANCE,
};
use glam::Vec3;

const WALK_SPEED: f32 = 4.317;
const SPRINT_SPEED: f32 = 5.612;
const SNEAK_SPEED: f32 = 1.3;
const GRAVITY: f32 = 28.0;
const JUMP_VELOCITY: f32 = 8.4;

#[inline]
fn lerp_angle(current: f32, target: f32, factor: f32) -> f32 {
    let diff = (target - current + std::f32::consts::PI).rem_euclid(std::f32::consts::TAU)
        - std::f32::consts::PI;
    current + diff * factor.clamp(0.0, 1.0)
}

impl Player {
    pub(super) fn step_movement(
        &mut self,
        dt: f32,
        input: &InputState,
        world: &impl WorldAccess,
        events: &mut EventBus,
    ) -> f32 {
        let sensitivity = 0.0022;
        self.yaw += input.mouse_delta_x * sensitivity;
        let max_pitch = match self.camera_mode {
            CameraMode::FirstPerson => 89.9_f32.to_radians(),
            CameraMode::ThirdPerson => 80.0_f32.to_radians(),
        };
        self.pitch = (self.pitch - input.mouse_delta_y * sensitivity).clamp(-max_pitch, max_pitch);

        // Só permite correr se tiver mais de 6.0 de fome (3 pernis), como no Minecraft.
        // Em 3ª pessoa moderna, o personagem gira na direção do movimento e pode correr em qualquer direção.
        self.is_sneaking = input.sneak;
        let has_move_input = input.forward.abs() > 1e-4 || input.right.abs() > 1e-4;
        let can_sprint_dir = match self.camera_mode {
            CameraMode::FirstPerson => input.forward > 0.0,
            CameraMode::ThirdPerson => has_move_input,
        };
        if input.sprint && can_sprint_dir && !self.is_sneaking && self.hunger > 6.0 {
            self.is_sprinting = true;
        } else if !can_sprint_dir || self.is_sneaking || self.hunger <= 6.0 {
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

        // Em 1ª pessoa o corpo acompanha a câmera; em 3ª pessoa moderna, o corpo é independente
        // da direção da câmera: não gira ao orbitar parado e orienta-se suavemente pela direção de movimento.
        match self.camera_mode {
            CameraMode::FirstPerson => {
                self.body_yaw = self.yaw;
            }
            CameraMode::ThirdPerson => {
                if wish_dir.length_squared() > 1e-4 {
                    let target_body_yaw = wish_dir.z.atan2(wish_dir.x);
                    self.body_yaw = lerp_angle(self.body_yaw, target_body_yaw, (14.0 * dt).min(1.0));
                }
            }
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
        let dy = self.velocity.y * dt;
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

        // Atualiza fase e intensidade da animação de caminhada/idle/braço
        self.anim_time += dt;
        if self.arm_swing_timer > 0.0 {
            self.arm_swing_timer = (self.arm_swing_timer - dt).max(0.0);
        }

        let post_horiz_speed = Vec3::new(self.velocity.x, 0.0, self.velocity.z).length();
        if post_horiz_speed > 0.15 {
            self.walk_anim_phase += post_horiz_speed * dt * 2.6;
            let target_amt = (post_horiz_speed / WALK_SPEED).clamp(0.0, 1.25);
            self.walk_anim_amount += (target_amt - self.walk_anim_amount) * (14.0 * dt).min(1.0);
        } else {
            self.walk_anim_amount += (0.0 - self.walk_anim_amount) * (12.0 * dt).min(1.0);
        }

        // Resolução de colisão da câmera orbital em 3ª pessoa (Spring Arm via Voxel DDA)
        if self.camera_mode == CameraMode::ThirdPerson {
            let pivot = self.third_person_pivot();
            let back_dir = -self.look_direction();
            let desired_dist = if let Some(hit) =
                raycast_voxel(pivot, back_dir, THIRD_PERSON_DISTANCE + 0.35, world)
            {
                (hit.distance - 0.25).clamp(THIRD_PERSON_MIN_DISTANCE, THIRD_PERSON_DISTANCE)
            } else {
                THIRD_PERSON_DISTANCE
            };

            if desired_dist < self.camera_distance {
                self.camera_distance = desired_dist;
            } else {
                self.camera_distance +=
                    (desired_dist - self.camera_distance) * (10.0 * dt).min(1.0);
            }
        }

        hitbox_height
    }

    fn has_support_at(&self, pos: Vec3, world: &impl WorldAccess) -> bool {
        let probe = Aabb::from_feet(pos - Vec3::new(0.0, 0.05, 0.0), PLAYER_WIDTH, 0.1);
        probe.intersects_world(world)
    }
}
