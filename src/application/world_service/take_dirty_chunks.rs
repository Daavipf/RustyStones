use super::WorldService;
use crate::domain::chunk::ChunkCoord;
use crate::domain::ports::TerrainGenerator;

impl<G: TerrainGenerator> WorldService<G> {
    pub fn take_dirty_chunks(&mut self) -> Vec<ChunkCoord> {
        self.take_dirty_chunks_budget(usize::MAX)
    }
}
