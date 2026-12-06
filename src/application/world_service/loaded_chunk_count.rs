use super::WorldService;
use crate::domain::ports::TerrainGenerator;

impl<G: TerrainGenerator> WorldService<G> {
    #[inline]
    pub fn loaded_chunk_count(&self) -> usize {
        self.chunks.len()
    }
}
