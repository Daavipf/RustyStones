use crate::domain::block::BlockId;
use crate::domain::chunk::{Chunk, CHUNK_DEPTH, CHUNK_WIDTH};
use crate::domain::ports::TerrainGenerator;

pub struct FlatWorldGenerator {
    pub surface_y: usize,
}

impl FlatWorldGenerator {
    pub fn new(surface_y: usize) -> Self {
        Self { surface_y }
    }
}

impl TerrainGenerator for FlatWorldGenerator {
    fn generate(&self, chunk: &mut Chunk) {
        for z in 0..CHUNK_DEPTH {
            for x in 0..CHUNK_WIDTH {
                for y in 0..=self.surface_y {
                    let block = if y == self.surface_y {
                        BlockId::Grass
                    } else if y + 1 == self.surface_y {
                        BlockId::Dirt
                    } else {
                        BlockId::Stone
                    };
                    chunk.set(x, y, z, block);
                }
            }
        }
    }
}
