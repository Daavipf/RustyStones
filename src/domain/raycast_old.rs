/*use glam::{IVec3, Vec3};

use super::entity::Entity;
use super::physics::Aabb;
use super::ports::WorldAccess;

#[derive(Debug, Clone, Copy)]
pub struct RaycastHit {
    pub block_pos: IVec3,
    pub face_normal: IVec3,
    pub distance: f32,
}

#[derive(Debug, Clone, Copy)]
pub struct EntityHit {
    pub entity_id: u64,
    pub distance: f32,
}

#[derive(Debug, Clone, Copy)]
pub enum RayTarget {
    Block(RaycastHit),
    Entity(EntityHit),
}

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

    let step = IVec3::new(
        if ray_dir.x >= 0.0 { 1 } else { -1 },
        if ray_dir.y >= 0.0 { 1 } else { -1 },
        if ray_dir.z >= 0.0 { 1 } else { -1 },
    );

    let t_delta = Vec3::new(
        if ray_dir.x.abs() > 1e-7 {
            (1.0 / ray_dir.x).abs()
        } else {
            f32::INFINITY
        },
        if ray_dir.y.abs() > 1e-7 {
            (1.0 / ray_dir.y).abs()
        } else {
            f32::INFINITY
        },
        if ray_dir.z.abs() > 1e-7 {
            (1.0 / ray_dir.z).abs()
        } else {
            f32::INFINITY
        },
    );

    let mut t_max = Vec3::new(
        if ray_dir.x > 0.0 {
            ((voxel.x + 1) as f32 - origin.x) * t_delta.x
        } else if ray_dir.x < 0.0 {
            (origin.x - voxel.x as f32) * t_delta.x
        } else {
            f32::INFINITY
        },
        if ray_dir.y > 0.0 {
            ((voxel.y + 1) as f32 - origin.y) * t_delta.y
        } else if ray_dir.y < 0.0 {
            (origin.y - voxel.y as f32) * t_delta.y
        } else {
            f32::INFINITY
        },
        if ray_dir.z > 0.0 {
            ((voxel.z + 1) as f32 - origin.z) * t_delta.z
        } else if ray_dir.z < 0.0 {
            (origin.z - voxel.z as f32) * t_delta.z
        } else {
            f32::INFINITY
        },
    );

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

/// Compara `t_entity` (Slab) e `t_block` (DDA): o alvo mais próximo da câmera recebe a interação.
pub fn raycast_target(
    origin: Vec3,
    dir: Vec3,
    block_reach: f32,
    entity_reach: f32,
    world: &impl WorldAccess,
    entities: &[Entity],
) -> (Option<RaycastHit>, Option<RayTarget>) {
    let block_hit = raycast_voxel(origin, dir, block_reach, world);
    let entity_hit = raycast_entity(origin, dir, entity_reach, entities);

    let resolved = match (entity_hit, block_hit) {
        (Some(e), Some(b)) => {
            if e.distance <= b.distance {
                Some(RayTarget::Entity(e))
            } else {
                Some(RayTarget::Block(b))
            }
        }
        (Some(e), None) => Some(RayTarget::Entity(e)),
        (None, Some(b)) => Some(RayTarget::Block(b)),
        (None, None) => None,
    };

    (block_hit, resolved)
}
*/
