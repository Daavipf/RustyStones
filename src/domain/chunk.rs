use super::block::BlockId;

pub const CHUNK_WIDTH: usize = 16;
pub const CHUNK_HEIGHT: usize = 64;
pub const CHUNK_DEPTH: usize = 16;
pub const CHUNK_VOLUME: usize = CHUNK_WIDTH * CHUNK_HEIGHT * CHUNK_DEPTH;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct ChunkCoord {
    pub x: i32,
    pub z: i32,
}

pub struct Chunk {
    pub coord: ChunkCoord,
    blocks: Box<[BlockId; CHUNK_VOLUME]>,
    /// 1 byte por voxel: bits 4..7 = skylight (0..15), bits 0..3 = blocklight (0..15).
    light: Box<[u8; CHUNK_VOLUME]>,
    pub dirty: bool,
}

impl Chunk {
    pub fn new(coord: ChunkCoord) -> Self {
        Self {
            coord,
            blocks: Box::new([BlockId::Air; CHUNK_VOLUME]),
            light: Box::new([0; CHUNK_VOLUME]),
            dirty: true,
        }
    }

    #[inline]
    fn index(x: usize, y: usize, z: usize) -> usize {
        (y * CHUNK_DEPTH + z) * CHUNK_WIDTH + x
    }

    #[inline]
    pub fn get(&self, x: usize, y: usize, z: usize) -> BlockId {
        self.blocks[Self::index(x, y, z)]
    }

    #[inline]
    pub fn set(&mut self, x: usize, y: usize, z: usize, block: BlockId) {
        self.blocks[Self::index(x, y, z)] = block;
        self.dirty = true;
    }

    /// Retorna o nível de skylight (0..=15) armazenado nos 4 bits superiores.
    #[inline]
    pub fn get_sky_light(&self, x: usize, y: usize, z: usize) -> u8 {
        (self.light[Self::index(x, y, z)] >> 4) & 0x0F
    }

    /// Atualiza o nível de skylight (0..=15) preservando os 4 bits de blocklight.
    #[inline]
    pub fn set_sky_light(&mut self, x: usize, y: usize, z: usize, level: u8) {
        let idx = Self::index(x, y, z);
        let clamped = level.min(15);
        self.light[idx] = (self.light[idx] & 0x0F) | (clamped << 4);
    }

    /// Retorna o nível de blocklight (0..=15) armazenado nos 4 bits inferiores.
    #[inline]
    pub fn get_block_light(&self, x: usize, y: usize, z: usize) -> u8 {
        self.light[Self::index(x, y, z)] & 0x0F
    }

    /// Atualiza o nível de blocklight (0..=15) preservando os 4 bits de skylight.
    #[inline]
    pub fn set_block_light(&mut self, x: usize, y: usize, z: usize, level: u8) {
        let idx = Self::index(x, y, z);
        let clamped = level.min(15);
        self.light[idx] = (self.light[idx] & 0xF0) | clamped;
    }
}
