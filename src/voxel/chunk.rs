use super::block::BlockId;
use super::lighting::MAX_SKYLIGHT;
use super::worldgen::{execute_stage, NeighborWindow3x3, WorldGenContext};

pub const CHUNK_SIZE: usize = 16;
pub const CHUNK_HEIGHT: usize = 64;
pub const CHUNK_VOLUME: usize = CHUNK_SIZE * CHUNK_HEIGHT * CHUNK_SIZE;

#[derive(Copy, Clone, Eq, PartialEq, Hash, Debug)]
pub struct ChunkCoord {
    pub x: i32,
    pub z: i32,
}

#[repr(u8)]
#[derive(Copy, Clone, Eq, PartialEq, Ord, PartialOrd, Hash, Debug)]
pub enum ChunkStage {
    Empty = 0,
    BaseTerrain = 1,
    Carved = 2,
    Surfaced = 3,
    Lit = 4,
    Ready = 5,
}

impl ChunkStage {
    #[inline]
    pub const fn next(self) -> Option<Self> {
        match self {
            Self::Empty => Some(Self::BaseTerrain),
            Self::BaseTerrain => Some(Self::Carved),
            Self::Carved => Some(Self::Surfaced),
            Self::Surfaced => Some(Self::Lit),
            Self::Lit => Some(Self::Ready),
            Self::Ready => None,
        }
    }

    #[inline]
    pub const fn is_at_least(self, required: Self) -> bool {
        (self as u8) >= (required as u8)
    }

    #[inline]
    pub const fn is_ready(self) -> bool {
        matches!(self, Self::Ready)
    }
}

pub struct Chunk {
    pub coord: ChunkCoord,
    pub blocks: Box<[BlockId; CHUNK_VOLUME]>,
    pub skylight: Box<[u8; CHUNK_VOLUME]>,
    pub stage: ChunkStage,
    pub in_flight: bool,
    pub dirty: bool,
}

impl Chunk {
    pub fn new(coord: ChunkCoord) -> Self {
        Self {
            coord,
            blocks: Box::new([BlockId::Air; CHUNK_VOLUME]),
            skylight: Box::new([MAX_SKYLIGHT; CHUNK_VOLUME]),
            stage: ChunkStage::Empty,
            in_flight: false,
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

    /// Execução síncrona completa através dos estágios do pipeline (compatibilidade e testes).
    pub fn generate_terrain(&mut self, seed: u64) {
        let ctx = WorldGenContext::with_default_config(seed);
        let empty_neighbors = NeighborWindow3x3 {
            chunks: [[None, None, None], [None, None, None], [None, None, None]],
        };
        for stage in [
            ChunkStage::BaseTerrain,
            ChunkStage::Carved,
            ChunkStage::Surfaced,
            ChunkStage::Lit,
        ] {
            let (blocks, skylight) = execute_stage(&ctx, self.coord, stage, &empty_neighbors);
            self.blocks = blocks;
            self.skylight = skylight;
        }
        self.stage = ChunkStage::Ready;
        self.in_flight = false;
        self.dirty = true;
    }
}
