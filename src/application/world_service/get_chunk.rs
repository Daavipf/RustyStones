use super::neighborhood::ChunkNeighborhood;
use super::WorldService;
use crate::domain::chunk::{Chunk, ChunkCoord};
use crate::domain::ports::TerrainGenerator;

impl<G: TerrainGenerator> WorldService<G> {
    #[inline]
    pub fn get_chunk(&self, coord: ChunkCoord) -> Option<&Chunk> {
        self.chunks.get(coord)
    }

    /// Extrai o snapshot 3x3 centrado em `coord` para geração de malha sem hashing.
    pub fn neighborhood(&self, coord: ChunkCoord) -> ChunkNeighborhood<'_> {
        let mut grid = [None; 9];
        for dz in -1..=1 {
            for dx in -1..=1 {
                let slot = ((dz + 1) * 3 + (dx + 1)) as usize;
                grid[slot] = self.chunks.get(ChunkCoord {
                    x: coord.x + dx,
                    z: coord.z + dz,
                });
            }
        }
        ChunkNeighborhood::new(coord, grid)
    }
}
