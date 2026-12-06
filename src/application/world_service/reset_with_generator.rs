use super::WorldService;
use crate::domain::chunk::ChunkCoord;
use crate::domain::ports::TerrainGenerator;

impl<G: TerrainGenerator> WorldService<G> {
    /// Reinicializa o mundo com um novo gerador, esvaziando os chunks na RAM e retornando
    /// suas coordenadas para limpeza na GPU via `remove_chunk_mesh`.
    pub fn reset_with_generator(&mut self, generator: G) -> Vec<ChunkCoord> {
        let removed_coords = self.clear_chunks();
        self.generator = generator;
        removed_coords
    }
}
