use crate::math::Vec3;

use super::block::BlockId;
use super::world::VoxelWorld;

#[derive(Copy, Clone, Debug, Eq, PartialEq)]
pub struct RaycastHit {
    pub block_pos: [i32; 3],
    pub normal: [i32; 3],
    pub block: BlockId,
}

/// DDA (Digital Differential Analyzer) Voxel Raycast em O(distância em voxels).
pub fn raycast_voxel(
    world: &VoxelWorld,
    origin: Vec3,
    direction: Vec3,
    max_distance: f32,
) -> Option<RaycastHit> {
    let dir = direction.normalize();
    if dir.dot(dir) < 1e-6 {
        return None;
    }

    let mut x = origin.x.floor() as i32;
    let mut y = origin.y.floor() as i32;
    let mut z = origin.z.floor() as i32;

    let step_x = if dir.x > 0.0 {
        1
    } else if dir.x < 0.0 {
        -1
    } else {
        0
    };
    let step_y = if dir.y > 0.0 {
        1
    } else if dir.y < 0.0 {
        -1
    } else {
        0
    };
    let step_z = if dir.z > 0.0 {
        1
    } else if dir.z < 0.0 {
        -1
    } else {
        0
    };

    let t_delta_x = if step_x != 0 {
        (1.0 / dir.x).abs()
    } else {
        f32::INFINITY
    };
    let t_delta_y = if step_y != 0 {
        (1.0 / dir.y).abs()
    } else {
        f32::INFINITY
    };
    let t_delta_z = if step_z != 0 {
        (1.0 / dir.z).abs()
    } else {
        f32::INFINITY
    };

    let mut t_max_x = if step_x > 0 {
        (x as f32 + 1.0 - origin.x) * t_delta_x
    } else if step_x < 0 {
        (origin.x - x as f32) * t_delta_x
    } else {
        f32::INFINITY
    };

    let mut t_max_y = if step_y > 0 {
        (y as f32 + 1.0 - origin.y) * t_delta_y
    } else if step_y < 0 {
        (origin.y - y as f32) * t_delta_y
    } else {
        f32::INFINITY
    };

    let mut t_max_z = if step_z > 0 {
        (z as f32 + 1.0 - origin.z) * t_delta_z
    } else if step_z < 0 {
        (origin.z - z as f32) * t_delta_z
    } else {
        f32::INFINITY
    };

    let mut normal = [0, 0, 0];
    let mut t = 0.0;

    while t <= max_distance {
        let block = world.get_block(x, y, z);
        if block.is_solid() {
            return Some(RaycastHit {
                block_pos: [x, y, z],
                normal,
                block,
            });
        }

        if t_max_x < t_max_y {
            if t_max_x < t_max_z {
                x += step_x;
                t = t_max_x;
                t_max_x += t_delta_x;
                normal = [-step_x, 0, 0];
            } else {
                z += step_z;
                t = t_max_z;
                t_max_z += t_delta_z;
                normal = [0, 0, -step_z];
            }
        } else if t_max_y < t_max_z {
            y += step_y;
            t = t_max_y;
            t_max_y += t_delta_y;
            normal = [0, -step_y, 0];
        } else {
            z += step_z;
            t = t_max_z;
            t_max_z += t_delta_z;
            normal = [0, 0, -step_z];
        }
    }

    None
}
