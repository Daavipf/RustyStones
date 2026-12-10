use super::WorldService;
use crate::domain::chunk::ChunkCoord;
use crate::domain::ports::TerrainGenerator;

impl<G: TerrainGenerator> WorldService<G> {
    pub(super) fn flush_touched_chunks(&mut self, touched_chunks: &[ChunkCoord]) {
        for &coord in touched_chunks {
            if let Some(chunk) = self.chunks.get_mut(coord) {
                chunk.dirty = true;
            }
        }
    }
}
