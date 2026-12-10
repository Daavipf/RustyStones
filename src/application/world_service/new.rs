use super::spatial_cache::ChunkSpatialCache;
use super::WorldService;
use crate::domain::ports::TerrainGenerator;

impl<G: TerrainGenerator> WorldService<G> {
    pub fn new(generator: G, render_distance: i32) -> Self {
        Self {
            chunks: ChunkSpatialCache::new(),
            generator,
            render_distance,
        }
    }
}
