use super::WorldService;
use crate::domain::chunk::ChunkCoord;
use crate::domain::ports::TerrainGenerator;
use std::collections::VecDeque;

impl<G: TerrainGenerator> WorldService<G> {
    pub(super) fn initialize_chunk_skylight(&mut self, coord: ChunkCoord, mark_neighbors: bool) {
        let mut queue = VecDeque::with_capacity(256);
        self.fill_vertical_skylight_and_seed_queue(coord, &mut queue, mark_neighbors);
        self.propagate_sky_light_bfs(queue, mark_neighbors);
    }
}
