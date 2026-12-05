use super::ports::WorldAccess;
use glam::{IVec3, Vec3};

#[derive(Debug, Clone, Copy)]
pub struct Aabb {
    pub min: Vec3,
    pub max: Vec3,
}

impl Aabb {
    pub fn from_feet(feet_pos: Vec3, width: f32, height: f32) -> Self {
        let half_w = width * 0.5;
        Self {
            min: Vec3::new(feet_pos.x - half_w, feet_pos.y, feet_pos.z - half_w),
            max: Vec3::new(
                feet_pos.x + half_w,
                feet_pos.y + height,
                feet_pos.z + half_w,
            ),
        }
    }

    pub fn unit_block(pos: IVec3) -> Self {
        let min = pos.as_vec3();
        Self {
            min,
            max: min + Vec3::ONE,
        }
    }

    pub fn overlaps(&self, other: &Aabb) -> bool {
        self.min.x < other.max.x
            && self.max.x > other.min.x
            && self.min.y < other.max.y
            && self.max.y > other.min.y
            && self.min.z < other.max.z
            && self.max.z > other.min.z
    }

    pub fn intersects_world(&self, world: &impl WorldAccess) -> bool {
        let min_x = self.min.x.floor() as i32;
        let max_x = (self.max.x - 1e-5).floor() as i32;
        let min_y = self.min.y.floor() as i32;
        let max_y = (self.max.y - 1e-5).floor() as i32;
        let min_z = self.min.z.floor() as i32;
        let max_z = (self.max.z - 1e-5).floor() as i32;

        for y in min_y..=max_y {
            for z in min_z..=max_z {
                for x in min_x..=max_x {
                    if world.get_block(x, y, z).is_solid() {
                        return true;
                    }
                }
            }
        }
        false
    }
}

/// Resolve o deslocamento no passo `dt` eixo por eixo contra blocos sólidos.
/// Retorna `(on_ground, hit_horizontal)`.
pub fn resolve_axis_collisions(
    pos: &mut Vec3,
    vel: &mut Vec3,
    width: f32,
    height: f32,
    dt: f32,
    world: &impl WorldAccess,
) -> (bool, bool) {
    let mut on_ground = false;
    let mut hit_horizontal = false;

    // 1. Eixo Y
    let prev_y = pos.y;
    pos.y += vel.y * dt;
    if Aabb::from_feet(*pos, width, height).intersects_world(world) {
        if vel.y < 0.0 {
            on_ground = true;
        }
        pos.y = prev_y;
        vel.y = 0.0;
    }

    // 2. Eixo X
    let prev_x = pos.x;
    pos.x += vel.x * dt;
    if Aabb::from_feet(*pos, width, height).intersects_world(world) {
        pos.x = prev_x;
        vel.x = 0.0;
        hit_horizontal = true;
    }

    // 3. Eixo Z
    let prev_z = pos.z;
    pos.z += vel.z * dt;
    if Aabb::from_feet(*pos, width, height).intersects_world(world) {
        pos.z = prev_z;
        vel.z = 0.0;
        hit_horizontal = true;
    }

    (on_ground, hit_horizontal)
}
