use super::WorldService;
use crate::domain::chunk::{ChunkCoord, CHUNK_DEPTH, CHUNK_WIDTH};
use crate::domain::ports::TerrainGenerator;
use glam::Vec3;

impl<G: TerrainGenerator> WorldService<G> {
    pub fn world_to_chunk_coord(pos: Vec3) -> ChunkCoord {
        ChunkCoord {
            x: (pos.x / CHUNK_WIDTH as f32).floor() as i32,
            z: (pos.z / CHUNK_DEPTH as f32).floor() as i32,
        }
    }
}
