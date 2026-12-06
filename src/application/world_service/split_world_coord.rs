use super::WorldService;
use crate::domain::chunk::{ChunkCoord, CHUNK_DEPTH, CHUNK_WIDTH};
use crate::domain::ports::TerrainGenerator;

impl<G: TerrainGenerator> WorldService<G> {
    #[inline]
    pub(super) fn split_world_coord(wx: i32, wz: i32) -> (ChunkCoord, usize, usize) {
        let coord = ChunkCoord {
            x: wx.div_euclid(CHUNK_WIDTH as i32),
            z: wz.div_euclid(CHUNK_DEPTH as i32),
        };
        let lx = wx.rem_euclid(CHUNK_WIDTH as i32) as usize;
        let lz = wz.rem_euclid(CHUNK_DEPTH as i32) as usize;
        (coord, lx, lz)
    }
}
