use super::super::physics::Aabb;
use super::super::ports::WorldAccess;
use super::Entity;
use glam::Vec3;

const MOB_GRAVITY: f32 = 28.0;
const MOB_JUMP_VELOCITY: f32 = 8.4;

impl Entity {
    pub(super) fn step_physics(
        &mut self,
        dt: f32,
        wish_dir: Vec3,
        speed_mult: f32,
        world: &impl WorldAccess,
    ) {
        let target_speed = self.kind.walk_speed() * speed_mult;
        let accel = if self.on_ground { 24.0 } else { 8.0 };
        self.velocity.x += (wish_dir.x * target_speed - self.velocity.x) * (accel * dt).min(1.0);
        self.velocity.z += (wish_dir.z * target_speed - self.velocity.z) * (accel * dt).min(1.0);

        if wish_dir.length_squared() > 0.01 {
            self.yaw = wish_dir.z.atan2(wish_dir.x);
        }

        // Física AABB Compartilhada + Pulo Automático em Degraus de 1 Bloco
        self.velocity.y -= MOB_GRAVITY * dt;
        let (w, h) = self.kind.dimensions();

        let dy = self.velocity.y * dt;
        self.position.y += dy;
        if Aabb::from_feet(self.position, w, h).intersects_world(world) {
            self.position.y -= dy;
            if dy < 0.0 {
                self.on_ground = true;
            }
            self.velocity.y = 0.0;
        } else if dy.abs() > 1e-4 {
            self.on_ground = false;
        }

        let dx = self.velocity.x * dt;
        let dz = self.velocity.z * dt;
        let mut hit_horizontal_wall = false;

        self.position.x += dx;
        if Aabb::from_feet(self.position, w, h).intersects_world(world) {
            self.position.x -= dx;
            self.velocity.x = 0.0;
            hit_horizontal_wall = true;
        }

        self.position.z += dz;
        if Aabb::from_feet(self.position, w, h).intersects_world(world) {
            self.position.z -= dz;
            self.velocity.z = 0.0;
            hit_horizontal_wall = true;
        }

        // Se colidiu com um obstáculo enquanto tenta andar, verifica se é um degrau de 1 bloco e pula
        if hit_horizontal_wall && self.on_ground && wish_dir.length_squared() > 0.05 {
            let probe_pos = self.position + Vec3::new(wish_dir.x * 0.45, 1.05, wish_dir.z * 0.45);
            if !Aabb::from_feet(probe_pos, w, h).intersects_world(world) {
                self.velocity.y = MOB_JUMP_VELOCITY;
                self.on_ground = false;
            }
        }

        let horiz_speed = Vec3::new(self.velocity.x, 0.0, self.velocity.z).length();
        if horiz_speed > 0.15 {
            self.walk_anim_phase += horiz_speed * dt * 4.5;
        } else {
            self.walk_anim_phase = 0.0;
        }
    }
}
