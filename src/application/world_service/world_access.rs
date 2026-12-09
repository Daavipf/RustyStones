use super::WorldService;
use crate::domain::block::BlockId;
use crate::domain::chunk::CHUNK_HEIGHT;
use crate::domain::ports::{TerrainGenerator, WorldAccess};

impl<G: TerrainGenerator> WorldAccess for WorldService<G> {
    fn get_block(&self, wx: i32, wy: i32, wz: i32) -> BlockId {
        if wy < 0 || wy >= CHUNK_HEIGHT as i32 {
            return BlockId::Air;
        }
        let (coord, lx, lz) = Self::split_world_coord(wx, wz);
        self.chunks
            .get(&coord)
            .map_or(BlockId::Air, |c| c.get(lx, wy as usize, lz))
    }

    fn set_block(&mut self, wx: i32, wy: i32, wz: i32, block: BlockId) -> bool {
        if wy < 0 || wy >= CHUNK_HEIGHT as i32 {
            return false;
        }
        let (coord, lx, lz) = Self::split_world_coord(wx, wz);
        if let Some(chunk) = self.chunks.get_mut(&coord) {
            let old_block = chunk.get(lx, wy as usize, lz);
            if old_block == block {
                return true;
            }
            chunk.set(lx, wy as usize, lz, block);
            self.mark_neighbors_dirty_at(coord, Some((lx, lz)));
            self.update_skylight_on_block_change(wx, wy, wz, block);
            true
        } else {
            false
        }
    }

    fn get_sky_light(&self, wx: i32, wy: i32, wz: i32) -> u8 {
        if wy >= CHUNK_HEIGHT as i32 {
            return 15;
        }
        if wy < 0 {
            return 0;
        }
        let (coord, lx, lz) = Self::split_world_coord(wx, wz);
        self.chunks
            .get(&coord)
            .map_or(15, |c| c.get_sky_light(lx, wy as usize, lz))
    }

    fn biome_tint_at(&self, wx: i32, wz: i32) -> ([f32; 3], [f32; 3]) {
        self.generator.biome_tint_at(wx, wz)
    }
}
