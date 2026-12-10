mod clear_chunks;
mod fill_vertical_skylight_and_seed_queue;
mod flush_touched_chunks;
mod generator;
mod get_chunk;
mod initialize_chunk_skylight;
mod loaded_chunk_count;
mod mark_neighbors_dirty_at;
pub mod neighborhood; // <-- Novo
mod new;
mod preload_around;
mod propagate_sky_light_bfs;
mod push_unique_coord;
mod reset_with_generator;
mod set_sky_light_tracked;
pub mod spatial_cache; // <-- Novo
mod split_world_coord;
mod take_dirty_chunks;
mod take_dirty_chunks_budget;
mod update_around;
mod update_skylight_on_block_change;
mod world_access;
mod world_to_chunk_coord;

use crate::domain::ports::TerrainGenerator;
use glam::IVec3;
use spatial_cache::ChunkSpatialCache;

pub(super) const NEIGHBOR_DIRS: [IVec3; 6] = [
    IVec3::new(1, 0, 0),
    IVec3::new(-1, 0, 0),
    IVec3::new(0, 1, 0),
    IVec3::new(0, -1, 0),
    IVec3::new(0, 0, 1),
    IVec3::new(0, 0, -1),
];

pub struct WorldService<G: TerrainGenerator> {
    pub(super) chunks: ChunkSpatialCache,
    pub(super) generator: G,
    pub(super) render_distance: i32,
}
