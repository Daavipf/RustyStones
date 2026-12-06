use super::WorldService;
use crate::domain::chunk::ChunkCoord;
use crate::domain::ports::TerrainGenerator;

impl<G: TerrainGenerator> WorldService<G> {
    /// Retira até `max_chunks` chunks sujos para remeshing amortizado por frame.
    /// Passe `usize::MAX` durante carregamento inicial/reset para enviar todos de uma vez.
    pub fn take_dirty_chunks_budget(&mut self, max_chunks: usize) -> Vec<ChunkCoord> {
        let mut result = Vec::with_capacity(max_chunks.min(16));
        for (coord, chunk) in self.chunks.iter_mut() {
            if result.len() >= max_chunks {
                break;
            }
            if chunk.dirty {
                chunk.dirty = false;
                result.push(*coord);
            }
        }
        result
    }
}
