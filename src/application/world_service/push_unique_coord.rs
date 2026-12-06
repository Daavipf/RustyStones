use super::WorldService;
use crate::domain::chunk::ChunkCoord;
use crate::domain::ports::TerrainGenerator;

impl<G: TerrainGenerator> WorldService<G> {
    #[inline]
    pub(super) fn push_unique_coord(list: &mut Vec<ChunkCoord>, coord: ChunkCoord) {
        if !list.contains(&coord) {
            list.push(coord);
        }
    }
}
