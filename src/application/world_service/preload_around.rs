use super::WorldService;
use crate::domain::chunk::{Chunk, ChunkCoord};
use crate::domain::ports::TerrainGenerator;
use glam::Vec3;
use std::collections::VecDeque;

impl<G: TerrainGenerator> WorldService<G> {
    /// Pré-carrega chunks em lote com um único passe BFS global ao final.
    pub fn preload_around(&mut self, player_pos: Vec3, radius: i32) {
        let center = Self::world_to_chunk_coord(player_pos);
        let mut inserted = Vec::new();

        for dz in -radius..=radius {
            for dx in -radius..=radius {
                let coord = ChunkCoord {
                    x: center.x + dx,
                    z: center.z + dz,
                };
                if !self.chunks.contains_key(&coord) {
                    let mut chunk = Chunk::new(coord);
                    self.generator.generate(&mut chunk);
                    self.chunks.insert(coord, chunk);
                    inserted.push(coord);
                }
            }
        }

        let mut batch_queue = VecDeque::with_capacity(inserted.len() * 128);
        for &coord in &inserted {
            self.fill_vertical_skylight_and_seed_queue(coord, &mut batch_queue, false);
        }
        self.propagate_sky_light_bfs(batch_queue, false);

        for chunk in self.chunks.values_mut() {
            chunk.dirty = true;
        }
    }
}
