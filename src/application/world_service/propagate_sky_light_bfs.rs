use super::{WorldService, NEIGHBOR_DIRS};
use crate::domain::chunk::CHUNK_HEIGHT;
use crate::domain::ports::{TerrainGenerator, WorldAccess};
use glam::IVec3;
use std::collections::VecDeque;

impl<G: TerrainGenerator> WorldService<G> {
    /// Espalha luz solar com decaimento `-1` por passo.
    /// Quando `mark_dirty` é `false`, não suja vizinhos durante pré-carregamento em lote.
    pub(super) fn propagate_sky_light_bfs(&mut self, mut queue: VecDeque<IVec3>, mark_dirty: bool) {
        let mut touched_chunks = Vec::with_capacity(8);

        while let Some(pos) = queue.pop_front() {
            let current_light = self.get_sky_light(pos.x, pos.y, pos.z);
            if current_light <= 1 {
                continue;
            }

            for dir in NEIGHBOR_DIRS {
                let next = pos + dir;
                if next.y < 0 || next.y >= CHUNK_HEIGHT as i32 {
                    continue;
                }

                let (n_coord, _, _) = Self::split_world_coord(next.x, next.z);
                if !self.chunks.contains_key(&n_coord) {
                    continue;
                }

                let opacity = self.get_block(next.x, next.y, next.z).light_opacity();
                if opacity >= 15 {
                    continue;
                }

                let step_decay = if dir.y == -1 && current_light == 15 && opacity == 0 {
                    0
                } else {
                    1 + opacity
                };

                let candidate_light = current_light.saturating_sub(step_decay);
                if candidate_light > self.get_sky_light(next.x, next.y, next.z) {
                    self.set_sky_light_tracked(
                        next.x,
                        next.y,
                        next.z,
                        candidate_light,
                        &mut touched_chunks,
                    );
                    if candidate_light > 1 {
                        queue.push_back(next);
                    }
                }
            }
        }

        if mark_dirty {
            self.flush_touched_chunks(&touched_chunks);
        }
    }
}
