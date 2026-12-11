use std::collections::HashMap;

use crate::ecs::Entity;

use super::block::BlockId;
use super::chunk::{Chunk, ChunkCoord, CHUNK_HEIGHT, CHUNK_SIZE};
use super::lighting::MAX_SKYLIGHT;

pub struct VoxelWorld {
    pub seed: u64,
    pub chunks: HashMap<ChunkCoord, Entity>,
    pub chunk_data: HashMap<ChunkCoord, Chunk>,
}

impl Default for VoxelWorld {
    fn default() -> Self {
        Self {
            seed: 202608,
            chunks: HashMap::new(),
            chunk_data: HashMap::new(),
        }
    }
}

impl VoxelWorld {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn reset_with_seed(&mut self, seed: u64) {
        self.seed = seed;
        self.chunks.clear();
        self.chunk_data.clear();
    }

    pub fn get_block(&self, wx: i32, wy: i32, wz: i32) -> BlockId {
        if wy < 0 || wy >= CHUNK_HEIGHT as i32 {
            return BlockId::Air;
        }
        let cx = wx.div_euclid(CHUNK_SIZE as i32);
        let cz = wz.div_euclid(CHUNK_SIZE as i32);
        let lx = wx.rem_euclid(CHUNK_SIZE as i32) as usize;
        let lz = wz.rem_euclid(CHUNK_SIZE as i32) as usize;

        self.chunk_data
            .get(&ChunkCoord { x: cx, z: cz })
            .map_or(BlockId::Air, |c| c.get(lx, wy as usize, lz))
    }

    pub fn get_skylight(&self, wx: i32, wy: i32, wz: i32) -> u8 {
        if wy >= CHUNK_HEIGHT as i32 {
            return MAX_SKYLIGHT;
        }
        if wy < 0 {
            return 0;
        }
        let cx = wx.div_euclid(CHUNK_SIZE as i32);
        let cz = wz.div_euclid(CHUNK_SIZE as i32);
        let lx = wx.rem_euclid(CHUNK_SIZE as i32) as usize;
        let lz = wz.rem_euclid(CHUNK_SIZE as i32) as usize;

        self.chunk_data
            .get(&ChunkCoord { x: cx, z: cz })
            .map_or(MAX_SKYLIGHT, |c| c.get_skylight(lx, wy as usize, lz))
    }

    pub fn set_block(&mut self, wx: i32, wy: i32, wz: i32, block: BlockId) -> bool {
        if wy < 0 || wy >= CHUNK_HEIGHT as i32 {
            return false;
        }
        let cx = wx.div_euclid(CHUNK_SIZE as i32);
        let cz = wz.div_euclid(CHUNK_SIZE as i32);
        let lx = wx.rem_euclid(CHUNK_SIZE as i32) as usize;
        let lz = wz.rem_euclid(CHUNK_SIZE as i32) as usize;

        let coord = ChunkCoord { x: cx, z: cz };
        let Some(chunk) = self.chunk_data.get_mut(&coord) else {
            return false;
        };

        if !chunk.stage.is_ready() {
            return false;
        }

        if chunk.get(lx, wy as usize, lz) == block {
            return false;
        }

        chunk.set(lx, wy as usize, lz, block);
        chunk.recompute_column_skylight(lx, lz);
        chunk.dirty = true;

        if lx == 0 {
            self.mark_dirty(ChunkCoord { x: cx - 1, z: cz });
        } else if lx == CHUNK_SIZE - 1 {
            self.mark_dirty(ChunkCoord { x: cx + 1, z: cz });
        }

        if lz == 0 {
            self.mark_dirty(ChunkCoord { x: cx, z: cz - 1 });
        } else if lz == CHUNK_SIZE - 1 {
            self.mark_dirty(ChunkCoord { x: cx, z: cz + 1 });
        }

        true
    }

    #[inline]
    fn mark_dirty(&mut self, coord: ChunkCoord) {
        if let Some(chunk) = self.chunk_data.get_mut(&coord) {
            chunk.dirty = true;
        }
    }
}
