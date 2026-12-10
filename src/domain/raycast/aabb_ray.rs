use glam::Vec3;

use crate::components::{Collider, Health, MobBrain, Transform};
use crate::domain::physics::Aabb;
use crate::ecs::World;

use super::EntityHit;

#[inline]
pub fn intersect_ray_aabb_slab(origin: Vec3, dir: Vec3, aabb: Aabb, max_dist: f32) -> Option<f32> {
    let mut t_min = 0.0_f32;
    let mut t_max = max_dist;

    for axis in 0..3 {
        let d = dir[axis];
        if d.abs() < 1e-7 {
            if origin[axis] < aabb.min[axis] || origin[axis] > aabb.max[axis] {
                return None;
            }
        } else {
            let inv_d = 1.0 / d;
            let mut t1 = (aabb.min[axis] - origin[axis]) * inv_d;
            let mut t2 = (aabb.max[axis] - origin[axis]) * inv_d;

            if t1 > t2 {
                std::mem::swap(&mut t1, &mut t2);
            }

            t_min = t_min.max(t1);
            t_max = t_max.min(t2);

            if t_max < t_min {
                return None;
            }
        }
    }

    Some(t_min)
}

/// Testa interseção Raio-AABB contra todos os mobs ativos no `ecs::World`.
pub fn raycast_entity(origin: Vec3, dir: Vec3, max_dist: f32, ecs: &World) -> Option<EntityHit> {
    let mobs = ecs.storage::<MobBrain>()?;
    let transforms = ecs.storage::<Transform>()?;
    let colliders = ecs.storage::<Collider>()?;
    let healths = ecs.storage::<Health>()?;

    let mut closest: Option<EntityHit> = None;

    for (idx, _) in mobs.iter() {
        let Some(health) = healths.get(idx) else {
            continue;
        };
        if health.is_dead() {
            continue;
        }
        let (Some(transform), Some(col)) = (transforms.get(idx), colliders.get(idx)) else {
            continue;
        };

        let aabb = Aabb::from_feet(transform.position, col.width, col.height);
        if let Some(t) = intersect_ray_aabb_slab(origin, dir, aabb, max_dist) {
            if closest.map_or(true, |best| t < best.distance) {
                closest = Some(EntityHit {
                    entity_index: idx,
                    distance: t,
                });
            }
        }
    }

    closest
}
