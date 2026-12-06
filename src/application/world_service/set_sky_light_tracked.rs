use super::WorldService;
use crate::domain::chunk::{ChunkCoord, CHUNK_DEPTH, CHUNK_HEIGHT, CHUNK_WIDTH};
use crate::domain::ports::TerrainGenerator;

impl<G: TerrainGenerator> WorldService<G> {
    /// Atualiza o skylight de um voxel sem disparar `mark_neighbors_dirty` repetidamente.
    /// Registra o chunk afetado em `touched_chunks` para marcação única ao final do passe.
    #[inline]
    pub(super) fn set_sky_light_tracked(
        &mut self,
        wx: i32,
        wy: i32,
        wz: i32,
        level: u8,
        touched_chunks: &mut Vec<ChunkCoord>,
    ) -> bool {
        if wy < 0 || wy >= CHUNK_HEIGHT as i32 {
            return false;
        }
        let (coord, lx, lz) = Self::split_world_coord(wx, wz);
        if let Some(chunk) = self.chunks.get_mut(&coord) {
            if chunk.get_sky_light(lx, wy as usize, lz) != level {
                chunk.set_sky_light(lx, wy as usize, lz, level);
                Self::push_unique_coord(touched_chunks, coord);
                if lx == 0 {
                    Self::push_unique_coord(
                        touched_chunks,
                        ChunkCoord {
                            x: coord.x - 1,
                            z: coord.z,
                        },
                    );
                } else if lx == CHUNK_WIDTH - 1 {
                    Self::push_unique_coord(
                        touched_chunks,
                        ChunkCoord {
                            x: coord.x + 1,
                            z: coord.z,
                        },
                    );
                }
                if lz == 0 {
                    Self::push_unique_coord(
                        touched_chunks,
                        ChunkCoord {
                            x: coord.x,
                            z: coord.z - 1,
                        },
                    );
                } else if lz == CHUNK_DEPTH - 1 {
                    Self::push_unique_coord(
                        touched_chunks,
                        ChunkCoord {
                            x: coord.x,
                            z: coord.z + 1,
                        },
                    );
                }
                return true;
            }
        }
        false
    }
}
