use glam::Vec3;

use crate::domain::entity::Entity;
use crate::domain::physics::Aabb;

use super::EntityHit;

/// Método Slab (Interseção Raio vs AABB) otimizado.
/// Retorna a distância paramétrica `t` da entrada do raio na caixa, se houver colisão dentro de `[0.0, max_dist]`.
#[inline]
pub fn intersect_ray_aabb_slab(origin: Vec3, dir: Vec3, aabb: Aabb, max_dist: f32) -> Option<f32> {
    let mut t_min = 0.0_f32;
    let mut t_max = max_dist;

    for axis in 0..3 {
        let d = dir[axis];
        if d.abs() < 1e-7 {
            // Raio paralelo aos planos deste eixo: se a origem estiver fora do slab, não há interseção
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

/// Testa interseção Raio-AABB contra todas as entidades ativas e retorna a mais próxima (`t_entity`).
pub fn raycast_entity(
    origin: Vec3,
    dir: Vec3,
    max_dist: f32,
    entities: &[Entity],
) -> Option<EntityHit> {
    let mut closest: Option<EntityHit> = None;

    for ent in entities {
        if ent.health.is_dead() {
            continue;
        }
        if let Some(t) = intersect_ray_aabb_slab(origin, dir, ent.aabb(), max_dist) {
            if closest.map_or(true, |best| t < best.distance) {
                closest = Some(EntityHit {
                    entity_id: ent.id,
                    distance: t,
                });
            }
        }
    }

    closest
}
