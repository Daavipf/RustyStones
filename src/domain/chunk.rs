// src/domain/chunk.rs
use super::block::BlockId;

pub const CHUNK_WIDTH: usize = 16;
pub const CHUNK_HEIGHT: usize = 64;
pub const CHUNK_DEPTH: usize = 16;
pub const CHUNK_VOLUME: usize = CHUNK_WIDTH * CHUNK_HEIGHT * CHUNK_DEPTH;
pub const LAYER_AREA: u16 = (CHUNK_WIDTH * CHUNK_DEPTH) as u16;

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
    /// Contagem de blocos != Air por camada Y (0..=256) para early-exit DOD no mesher.
    non_air_per_layer: [u16; CHUNK_HEIGHT],
    /// Contagem de blocos opacos por camada Y (0..=256).
    opaque_per_layer: [u16; CHUNK_HEIGHT],
    /// Maior índice Y contendo algum bloco != Air (0 se vazio).
    max_non_air_y: u8,
    pub dirty: bool,
}

impl Chunk {
    pub fn new(coord: ChunkCoord) -> Self {
        Self {
            coord,
            blocks: Box::new([BlockId::Air; CHUNK_VOLUME]),
            light: Box::new([0; CHUNK_VOLUME]),
            non_air_per_layer: [0; CHUNK_HEIGHT],
            opaque_per_layer: [0; CHUNK_HEIGHT],
            max_non_air_y: 0,
            dirty: true,
        }
    }

    #[inline]
    pub const fn index(x: usize, y: usize, z: usize) -> usize {
        (y * CHUNK_DEPTH + z) * CHUNK_WIDTH + x
    }

    #[inline]
    pub fn get(&self, x: usize, y: usize, z: usize) -> BlockId {
        self.blocks[Self::index(x, y, z)]
    }

    #[inline]
    pub fn set(&mut self, x: usize, y: usize, z: usize, block: BlockId) {
        let idx = Self::index(x, y, z);
        let old = self.blocks[idx];
        if old == block {
            return;
        }

        self.blocks[idx] = block;
        self.dirty = true;

        let was_non_air = old != BlockId::Air;
        let is_non_air = block != BlockId::Air;
        if was_non_air != is_non_air {
            if is_non_air {
                self.non_air_per_layer[y] += 1;
                if y as u8 > self.max_non_air_y {
                    self.max_non_air_y = y as u8;
                }
            } else {
                self.non_air_per_layer[y] = self.non_air_per_layer[y].saturating_sub(1);
                if self.non_air_per_layer[y] == 0 && y as u8 == self.max_non_air_y {
                    self.recompute_max_non_air_y();
                }
            }
        }

        let was_opaque = old.is_opaque();
        let is_opaque = block.is_opaque();
        if was_opaque != is_opaque {
            if is_opaque {
                self.opaque_per_layer[y] += 1;
            } else {
                self.opaque_per_layer[y] = self.opaque_per_layer[y].saturating_sub(1);
            }
        }
    }

    fn recompute_max_non_air_y(&mut self) {
        self.max_non_air_y = (0..CHUNK_HEIGHT)
            .rev()
            .find(|&y| self.non_air_per_layer[y] > 0)
            .unwrap_or(0) as u8;
    }

    #[inline]
    pub fn is_layer_empty(&self, y: usize) -> bool {
        self.non_air_per_layer[y] == 0
    }

    #[inline]
    pub fn is_layer_fully_opaque(&self, y: usize) -> bool {
        self.opaque_per_layer[y] == LAYER_AREA
    }

    #[inline]
    pub fn max_non_air_y(&self) -> usize {
        self.max_non_air_y as usize
    }

    #[inline]
    pub fn blocks_slice(&self) -> &[BlockId; CHUNK_VOLUME] {
        &self.blocks
    }

    #[inline]
    pub fn light_slice(&self) -> &[u8; CHUNK_VOLUME] {
        &self.light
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
