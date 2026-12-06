use super::WorldService;
use crate::domain::chunk::{Chunk, ChunkCoord};
use crate::domain::ports::TerrainGenerator;
use glam::Vec3;

impl<G: TerrainGenerator> WorldService<G> {
    /// Gera no máximo 1 chunk novo por frame ao redor do jogador para evitar engasgos.
    pub fn update_around(&mut self, player_pos: Vec3) -> (Vec<ChunkCoord>, Vec<ChunkCoord>) {
        let center = Self::world_to_chunk_coord(player_pos);
        let mut newly_generated = Vec::new();

        'outer: for r in 0..=self.render_distance {
            for dz in -r..=r {
                for dx in -r..=r {
                    if dx.abs() != r && dz.abs() != r {
                        continue;
                    }
                    let coord = ChunkCoord {
                        x: center.x + dx,
                        z: center.z + dz,
                    };
                    if !self.chunks.contains_key(&coord) {
                        let mut chunk = Chunk::new(coord);
                        self.generator.generate(&mut chunk);
                        self.chunks.insert(coord, chunk);
                        self.initialize_chunk_skylight(coord, true);
                        newly_generated.push(coord);
                        self.mark_neighbors_dirty_at(coord, None);
                        break 'outer;
                    }
                }
            }
        }

        let unload_dist = self.render_distance + 2;
        let mut unloaded = Vec::new();
        self.chunks.retain(|coord, _| {
            let keep = (coord.x - center.x).abs() <= unload_dist
                && (coord.z - center.z).abs() <= unload_dist;
            if !keep {
                unloaded.push(*coord);
            }
            keep
        });

        (newly_generated, unloaded)
    }
}
