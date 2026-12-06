use super::WorldService;
use crate::domain::chunk::ChunkCoord;
use crate::domain::ports::TerrainGenerator;

impl<G: TerrainGenerator> WorldService<G> {
    /// Remove todos os chunks carregados sem substituir o gerador atual.
    pub fn clear_chunks(&mut self) -> Vec<ChunkCoord> {
        self.chunks.drain().map(|(coord, _)| coord).collect()
    }
}
