use super::ports::WorldAccess;
use glam::{IVec3, Vec3};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RaycastHit {
    pub block_pos: IVec3,
    pub face_normal: IVec3,
}

/// Algoritmo 3D DDA (Amanatides & Woo) para travessia exata em grade voxel.
pub fn raycast_voxel(
    origin: Vec3,
    direction: Vec3,
    max_distance: f32,
    world: &impl WorldAccess,
) -> Option<RaycastHit> {
    let dir = direction.normalize_or_zero();
    if dir == Vec3::ZERO {
        return None;
    }

    let mut voxel = IVec3::new(
        origin.x.floor() as i32,
        origin.y.floor() as i32,
        origin.z.floor() as i32,
    );

    let step = IVec3::new(
        if dir.x >= 0.0 { 1 } else { -1 },
        if dir.y >= 0.0 { 1 } else { -1 },
        if dir.z >= 0.0 { 1 } else { -1 },
    );

    let t_delta = Vec3::new(
        if dir.x.abs() > 1e-6 {
            (1.0 / dir.x).abs()
        } else {
            f32::INFINITY
        },
        if dir.y.abs() > 1e-6 {
            (1.0 / dir.y).abs()
        } else {
            f32::INFINITY
        },
        if dir.z.abs() > 1e-6 {
            (1.0 / dir.z).abs()
        } else {
            f32::INFINITY
        },
    );

    let mut t_max = Vec3::new(
        if dir.x >= 0.0 {
            ((voxel.x as f32 + 1.0) - origin.x) * t_delta.x
        } else {
            (origin.x - voxel.x as f32) * t_delta.x
        },
        if dir.y >= 0.0 {
            ((voxel.y as f32 + 1.0) - origin.y) * t_delta.y
        } else {
            (origin.y - voxel.y as f32) * t_delta.y
        },
        if dir.z >= 0.0 {
            ((voxel.z as f32 + 1.0) - origin.z) * t_delta.z
        } else {
            (origin.z - voxel.z as f32) * t_delta.z
        },
    );

    let mut face_normal = IVec3::ZERO;
    let mut distance = 0.0;

    while distance <= max_distance {
        if world.get_block(voxel.x, voxel.y, voxel.z).is_solid() {
            return Some(RaycastHit {
                block_pos: voxel,
                face_normal,
            });
        }

        if t_max.x < t_max.y {
            if t_max.x < t_max.z {
                distance = t_max.x;
                voxel.x += step.x;
                t_max.x += t_delta.x;
                face_normal = IVec3::new(-step.x, 0, 0);
            } else {
                distance = t_max.z;
                voxel.z += step.z;
                t_max.z += t_delta.z;
                face_normal = IVec3::new(0, 0, -step.z);
            }
        } else if t_max.y < t_max.z {
            distance = t_max.y;
            voxel.y += step.y;
            t_max.y += t_delta.y;
            face_normal = IVec3::new(0, -step.y, 0);
        } else {
            distance = t_max.z;
            voxel.z += step.z;
            t_max.z += t_delta.z;
            face_normal = IVec3::new(0, 0, -step.z);
        }
    }

    None
}
