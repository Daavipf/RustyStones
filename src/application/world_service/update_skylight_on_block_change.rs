use super::{WorldService, NEIGHBOR_DIRS};
use crate::domain::block::BlockId;
use crate::domain::chunk::CHUNK_HEIGHT;
use crate::domain::ports::{TerrainGenerator, WorldAccess};
use glam::IVec3;
use std::collections::VecDeque;

impl<G: TerrainGenerator> WorldService<G> {
    /// Recalcula a skylight localmente após alteração de um bloco em `(wx, wy, wz)`.
    pub(super) fn update_skylight_on_block_change(
        &mut self,
        wx: i32,
        wy: i32,
        wz: i32,
        new_block: BlockId,
    ) {
        let old_light = self.get_sky_light(wx, wy, wz);
        let new_opacity = new_block.light_opacity();

        let mut remove_queue: VecDeque<(IVec3, u8)> = VecDeque::new();
        let mut add_queue: VecDeque<IVec3> = VecDeque::new();
        let mut touched_chunks = Vec::with_capacity(8);

        if old_light > 0 && new_opacity > 0 {
            self.set_sky_light_tracked(wx, wy, wz, 0, &mut touched_chunks);
            remove_queue.push_back((IVec3::new(wx, wy, wz), old_light));
        }

        while let Some((pos, prev_level)) = remove_queue.pop_front() {
            for dir in NEIGHBOR_DIRS {
                let next = pos + dir;
                if next.y < 0 || next.y >= CHUNK_HEIGHT as i32 {
                    continue;
                }
                let (n_coord, _, _) = Self::split_world_coord(next.x, next.z);
                if !self.chunks.contains_key(&n_coord) {
                    continue;
                }

                let neighbor_light = self.get_sky_light(next.x, next.y, next.z);
                if neighbor_light == 0 {
                    continue;
                }

                let was_fed_by_pos = neighbor_light < prev_level
                    || (dir.y == -1 && prev_level == 15 && neighbor_light == 15);

                if was_fed_by_pos {
                    self.set_sky_light_tracked(next.x, next.y, next.z, 0, &mut touched_chunks);
                    remove_queue.push_back((next, neighbor_light));
                } else {
                    add_queue.push_back(next);
                }
            }
        }

        if new_opacity < 15 {
            let above_light = if wy + 1 >= CHUNK_HEIGHT as i32 {
                15
            } else {
                self.get_sky_light(wx, wy + 1, wz)
            };

            let mut best_incoming = if above_light == 15 && new_opacity == 0 {
                15
            } else {
                above_light.saturating_sub(1 + new_opacity)
            };

            for dir in NEIGHBOR_DIRS {
                if dir.y == 1 {
                    continue;
                }
                let n = IVec3::new(wx, wy, wz) + dir;
                if n.y < 0 || n.y >= CHUNK_HEIGHT as i32 {
                    continue;
                }
                let n_light = self.get_sky_light(n.x, n.y, n.z);
                if n_light > 0 {
                    add_queue.push_back(n);
                    best_incoming = best_incoming.max(n_light.saturating_sub(1 + new_opacity));
                }
            }

            if best_incoming > self.get_sky_light(wx, wy, wz) {
                self.set_sky_light_tracked(wx, wy, wz, best_incoming, &mut touched_chunks);
                add_queue.push_back(IVec3::new(wx, wy, wz));
            }
        }

        self.flush_touched_chunks(&touched_chunks);
        self.propagate_sky_light_bfs(add_queue, true);
    }
}
