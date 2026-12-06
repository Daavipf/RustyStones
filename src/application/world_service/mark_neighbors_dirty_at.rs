use super::WorldService;
use crate::domain::chunk::{ChunkCoord, CHUNK_DEPTH, CHUNK_WIDTH};
use crate::domain::ports::TerrainGenerator;

impl<G: TerrainGenerator> WorldService<G> {
    pub(super) fn mark_neighbors_dirty_at(
        &mut self,
        coord: ChunkCoord,
        local: Option<(usize, usize)>,
    ) {
        let offsets = [
            (-1, 0, local.map_or(true, |(lx, _)| lx == 0)),
            (1, 0, local.map_or(true, |(lx, _)| lx == CHUNK_WIDTH - 1)),
            (0, -1, local.map_or(true, |(_, lz)| lz == 0)),
            (0, 1, local.map_or(true, |(_, lz)| lz == CHUNK_DEPTH - 1)),
        ];

        for (ox, oz, should_mark) in offsets {
            if should_mark {
                if let Some(neighbor) = self.chunks.get_mut(&ChunkCoord {
                    x: coord.x + ox,
                    z: coord.z + oz,
                }) {
                    neighbor.dirty = true;
                }
            }
        }
    }
}
