use super::physics::Aabb;
use super::ports::{InputState, WorldAccess};
use glam::{Mat4, Vec3};

const WALK_SPEED: f32 = 4.317;
const SPRINT_SPEED: f32 = 5.612;
const SNEAK_SPEED: f32 = 1.3;
const GRAVITY: f32 = 28.0;
const JUMP_VELOCITY: f32 = 8.4; // Atinge ~1.25 blocos de altura
const PLAYER_WIDTH: f32 = 0.6;
const STAND_HEIGHT: f32 = 1.8;
const SNEAK_HEIGHT: f32 = 1.5;
const STAND_EYE_HEIGHT: f32 = 1.62;
const SNEAK_EYE_HEIGHT: f32 = 1.27;

pub struct Player {
    pub position: Vec3, // Centro da base (pés)
    pub velocity: Vec3,
    pub yaw: f32,
    pub pitch: f32,
    pub on_ground: bool,
    pub is_sneaking: bool,
    pub is_sprinting: bool,
    current_eye_height: f32,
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
        }
    }

    pub fn update(&mut self, dt: f32, input: &InputState, world: &impl WorldAccess) {
        let sensitivity = 0.0022;
        self.yaw += input.mouse_delta_x * sensitivity;
        self.pitch = (self.pitch - input.mouse_delta_y * sensitivity)
            .clamp(-89.9_f32.to_radians(), 89.9_f32.to_radians());

        // Estado de agachar e correr
        self.is_sneaking = input.sneak;
        if input.sprint && input.forward > 0.0 && !self.is_sneaking {
            self.is_sprinting = true;
        } else if input.forward <= 0.0 || self.is_sneaking {
            self.is_sprinting = false;
        }

        let target_speed = if self.is_sneaking {
            SNEAK_SPEED
        } else if self.is_sprinting {
            SPRINT_SPEED
        } else {
            WALK_SPEED
        };

        let forward_dir = Vec3::new(self.yaw.cos(), 0.0, self.yaw.sin()).normalize();
        let right_dir = Vec3::new(-forward_dir.z, 0.0, forward_dir.x);

        let mut wish_dir = forward_dir * input.forward + right_dir * input.right;
        if wish_dir.length_squared() > 0.0 {
            wish_dir = wish_dir.normalize();
        }

        // Inércia horizontal diferente no chão e no ar
        let accel = if self.on_ground { 50.0 } else { 12.0 };
        let target_vel_x = wish_dir.x * target_speed;
        let target_vel_z = wish_dir.z * target_speed;

        self.velocity.x += (target_vel_x - self.velocity.x) * (accel * dt).min(1.0);
        self.velocity.z += (target_vel_z - self.velocity.z) * (accel * dt).min(1.0);

        // Pulo e Gravidade
        if input.jump && self.on_ground {
            self.velocity.y = JUMP_VELOCITY;
            self.on_ground = false;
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

        // Prevenção de queda na borda ao agachar (mecânica clássica do Shift)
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

        // Resolução de colisão separada por eixo (Y -> X -> Z)
        self.position.y += dy;
        if Aabb::from_feet(self.position, PLAYER_WIDTH, hitbox_height).intersects_world(world) {
            self.position.y -= dy;
            if dy < 0.0 {
                self.on_ground = true;
            }
            self.velocity.y = 0.0;
        } else if dy.abs() > 1e-4 {
            self.on_ground = false;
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
        let eye = self.eye_position();
        let look_dir = Vec3::new(
            self.yaw.cos() * self.pitch.cos(),
            self.pitch.sin(),
            self.yaw.sin() * self.pitch.cos(),
        )
        .normalize();
        Mat4::look_to_rh(eye, look_dir, Vec3::Y)
    }
}
