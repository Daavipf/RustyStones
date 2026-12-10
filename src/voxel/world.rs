use std::collections::HashMap;

use crate::ecs::Entity;

use super::block::BlockId;
use super::chunk::{Chunk, ChunkCoord, CHUNK_HEIGHT, CHUNK_SIZE};

#[derive(Default)]
pub struct VoxelWorld {
    pub chunks: HashMap<ChunkCoord, Entity>,
    pub chunk_data: HashMap<ChunkCoord, Chunk>,
}

impl VoxelWorld {
    pub fn new() -> Self {
        Self::default()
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
}
