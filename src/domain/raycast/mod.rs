mod aabb_ray;
mod voxel_dda;

pub use aabb_ray::{intersect_ray_aabb_slab, raycast_entity};
pub use voxel_dda::raycast_voxel;

use glam::{IVec3, Vec3};

use super::entity::Entity;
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
