use super::ports::WorldAccess;
use glam::Vec3;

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
