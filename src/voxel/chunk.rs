use super::block::BlockId;
use super::lighting::MAX_SKYLIGHT;

pub const CHUNK_SIZE: usize = 16;
pub const CHUNK_HEIGHT: usize = 64;
pub const CHUNK_VOLUME: usize = CHUNK_SIZE * CHUNK_HEIGHT * CHUNK_SIZE;

#[derive(Copy, Clone, Eq, PartialEq, Hash, Debug)]
pub struct ChunkCoord {
    pub x: i32,
    pub z: i32,
}

pub struct Chunk {
    pub coord: ChunkCoord,
    pub blocks: Box<[BlockId; CHUNK_VOLUME]>,
    pub skylight: Box<[u8; CHUNK_VOLUME]>,
    pub dirty: bool,
}

impl Chunk {
    pub fn new(coord: ChunkCoord) -> Self {
        Self {
            coord,
            blocks: Box::new([BlockId::Air; CHUNK_VOLUME]),
            skylight: Box::new([MAX_SKYLIGHT; CHUNK_VOLUME]),
            dirty: true,
        }
    }

    #[inline]
    pub fn index(x: usize, y: usize, z: usize) -> usize {
        x + z * CHUNK_SIZE + y * CHUNK_SIZE * CHUNK_SIZE
    }

    #[inline]
    pub fn get(&self, x: usize, y: usize, z: usize) -> BlockId {
        self.blocks[Self::index(x, y, z)]
    }

    #[inline]
    pub fn set(&mut self, x: usize, y: usize, z: usize, block: BlockId) {
        self.blocks[Self::index(x, y, z)] = block;
    }

    #[inline]
    pub fn get_skylight(&self, x: usize, y: usize, z: usize) -> u8 {
        self.skylight[Self::index(x, y, z)]
    }

    pub fn recompute_column_skylight(&mut self, x: usize, z: usize) {
        let mut light = MAX_SKYLIGHT;
        for y in (0..CHUNK_HEIGHT).rev() {
            let block = self.get(x, y, z);
            if block.is_opaque() {
                light = 0;
            } else if block.def().transparent && block != BlockId::Air {
                light = light.saturating_sub(1);
            }
            self.skylight[Self::index(x, y, z)] = light;
        }
    }

    pub fn recompute_all_skylight(&mut self) {
        for z in 0..CHUNK_SIZE {
            for x in 0..CHUNK_SIZE {
                self.recompute_column_skylight(x, z);
            }
        }
    }

    pub fn generate_terrain(&mut self, seed: u64) {
        let wx0 = self.coord.x * CHUNK_SIZE as i32;
        let wz0 = self.coord.z * CHUNK_SIZE as i32;
        let seed_ox = ((seed & 0xFFFF) as f32) * 0.73;
        let seed_oz = (((seed >> 16) & 0xFFFF) as f32) * 0.61;

        for x in 0..CHUNK_SIZE {
            for z in 0..CHUNK_SIZE {
                let wx = (wx0 + x as i32) as f32 + seed_ox;
                let wz = (wz0 + z as i32) as f32 + seed_oz;

                let h1 = (wx * 0.06).sin() * 4.0 + (wz * 0.06).cos() * 4.0;
                let h2 = ((wx + wz) * 0.03).sin() * 3.0;
                let height = (18.0 + h1 + h2).clamp(4.0, (CHUNK_HEIGHT - 2) as f32) as usize;

                for y in 0..=height {
                    let block = if y == height {
                        BlockId::Grass
                    } else if y + 3 >= height {
                        BlockId::Dirt
                    } else {
                        BlockId::Stone
                    };
                    self.set(x, y, z, block);
                }
            }
        }
        self.recompute_all_skylight();
        self.dirty = true;
    }
}
