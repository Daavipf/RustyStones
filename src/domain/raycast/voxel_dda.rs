use glam::{IVec3, Vec3};

use crate::domain::ports::WorldAccess;

use super::RaycastHit;

/// Calcula `(step, t_delta, t_max)` para um único eixo do algoritmo DDA.
#[inline]
fn dda_axis_setup(origin: f32, dir: f32, voxel: i32) -> (i32, f32, f32) {
    let step = if dir >= 0.0 { 1 } else { -1 };

    let t_delta = if dir.abs() > 1e-7 {
        (1.0 / dir).abs()
    } else {
        f32::INFINITY
    };

    let t_max = if dir > 0.0 {
        ((voxel + 1) as f32 - origin) * t_delta
    } else if dir < 0.0 {
        (origin - voxel as f32) * t_delta
    } else {
        f32::INFINITY
    };

    (step, t_delta, t_max)
}

/// DDA (Digital Differential Analyzer) para interseção exata raio-voxel com distância `t_block`.
pub fn raycast_voxel(
    origin: Vec3,
    dir: Vec3,
    max_dist: f32,
    world: &impl WorldAccess,
) -> Option<RaycastHit> {
    let dir_len = dir.length();
    if dir_len < 1e-6 {
        return None;
    }
    let ray_dir = dir / dir_len;

    let mut voxel = IVec3::new(
        origin.x.floor() as i32,
        origin.y.floor() as i32,
        origin.z.floor() as i32,
    );

    let (step_x, t_delta_x, t_max_x) = dda_axis_setup(origin.x, ray_dir.x, voxel.x);
    let (step_y, t_delta_y, t_max_y) = dda_axis_setup(origin.y, ray_dir.y, voxel.y);
    let (step_z, t_delta_z, t_max_z) = dda_axis_setup(origin.z, ray_dir.z, voxel.z);

    let step = IVec3::new(step_x, step_y, step_z);
    let t_delta = Vec3::new(t_delta_x, t_delta_y, t_delta_z);
    let mut t_max = Vec3::new(t_max_x, t_max_y, t_max_z);

    let mut face_normal = IVec3::ZERO;
    let mut dist = 0.0_f32;

    while dist <= max_dist {
        if world.get_block(voxel.x, voxel.y, voxel.z).is_solid() {
            return Some(RaycastHit {
                block_pos: voxel,
                face_normal,
                distance: dist,
            });
        }

        if t_max.x < t_max.y {
            if t_max.x < t_max.z {
                dist = t_max.x;
                voxel.x += step.x;
                t_max.x += t_delta.x;
                face_normal = IVec3::new(-step.x, 0, 0);
            } else {
                dist = t_max.z;
                voxel.z += step.z;
                t_max.z += t_delta.z;
                face_normal = IVec3::new(0, 0, -step.z);
            }
        } else if t_max.y < t_max.z {
            dist = t_max.y;
            voxel.y += step.y;
            t_max.y += t_delta.y;
            face_normal = IVec3::new(0, -step.y, 0);
        } else {
            dist = t_max.z;
            voxel.z += step.z;
            t_max.z += t_delta.z;
            face_normal = IVec3::new(0, 0, -step.z);
        }
    }

    None
}
