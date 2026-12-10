// src/application/world_service/neighborhood.rs
use crate::domain::block::BlockId;
use crate::domain::chunk::{Chunk, ChunkCoord, CHUNK_DEPTH, CHUNK_HEIGHT, CHUNK_WIDTH};

/// Snapshot imutável 3x3 centrado em `center` para meshing e iluminação sem hashing.
/// Índices: `(dz + 1) * 3 + (dx + 1)` onde `dx, dz in -1..=1`.
pub struct ChunkNeighborhood<'a> {
    center_coord: ChunkCoord,
    chunks: [Option<&'a Chunk>; 9],
}

impl<'a> ChunkNeighborhood<'a> {
    pub fn new(center_coord: ChunkCoord, chunks: [Option<&'a Chunk>; 9]) -> Self {
        Self {
            center_coord,
            chunks,
        }
    }

    #[inline]
    pub fn center(&self) -> Option<&'a Chunk> {
        self.chunks[4]
    }

    /// Consulta rápida usando coordenadas locais relativas ao chunk central (`lx in -16..32`, `lz in -16..32`).
    #[inline]
    pub fn get_block_local(&self, lx: i32, wy: i32, lz: i32) -> BlockId {
        if wy < 0 || wy >= CHUNK_HEIGHT as i32 {
            return BlockId::Air;
        }
        let dx = lx.div_euclid(CHUNK_WIDTH as i32);
        let dz = lz.div_euclid(CHUNK_DEPTH as i32);
        if !(-1..=1).contains(&dx) || !(-1..=1).contains(&dz) {
            return BlockId::Air;
        }

        let slot = ((dz + 1) * 3 + (dx + 1)) as usize;
        match self.chunks[slot] {
            Some(chunk) => {
                let cx = lx.rem_euclid(CHUNK_WIDTH as i32) as usize;
                let cz = lz.rem_euclid(CHUNK_DEPTH as i32) as usize;
                chunk.get(cx, wy as usize, cz)
            }
            None => BlockId::Air,
        }
    }

    #[inline]
    pub fn get_sky_light_local(&self, lx: i32, wy: i32, lz: i32) -> u8 {
        if wy >= CHUNK_HEIGHT as i32 {
            return 15;
        }
        if wy < 0 {
            return 0;
        }
        let dx = lx.div_euclid(CHUNK_WIDTH as i32);
        let dz = lz.div_euclid(CHUNK_DEPTH as i32);
        if !(-1..=1).contains(&dx) || !(-1..=1).contains(&dz) {
            return 15;
        }

        let slot = ((dz + 1) * 3 + (dx + 1)) as usize;
        match self.chunks[slot] {
            Some(chunk) => {
                let cx = lx.rem_euclid(CHUNK_WIDTH as i32) as usize;
                let cz = lz.rem_euclid(CHUNK_DEPTH as i32) as usize;
                chunk.get_sky_light(cx, wy as usize, cz)
            }
            None => 15,
        }
    }

    #[inline]
    pub fn center_coord(&self) -> ChunkCoord {
        self.center_coord
    }
}
