use super::WorldService;
use crate::domain::chunk::{ChunkCoord, CHUNK_DEPTH, CHUNK_HEIGHT, CHUNK_WIDTH};
use crate::domain::ports::{TerrainGenerator, WorldAccess};
use glam::IVec3;
use std::collections::VecDeque;

impl<G: TerrainGenerator> WorldService<G> {
    /// Preenche a coluna vertical de skylight de um chunk e coleta apenas os pontos
    /// com gradiente horizontal/vertical para o BFS, evitando enfileirar o céu aberto inteiro.
    pub(super) fn fill_vertical_skylight_and_seed_queue(
        &mut self,
        coord: ChunkCoord,
        light_queue: &mut VecDeque<IVec3>,
        collect_external_borders: bool,
    ) {
        let base_wx = coord.x * CHUNK_WIDTH as i32;
        let base_wz = coord.z * CHUNK_DEPTH as i32;
        let mut column_heights = [[0usize; CHUNK_WIDTH]; CHUNK_DEPTH];

        // 1. Passe vertical descendente direto no chunk
        if let Some(chunk) = self.chunks.get_mut(&coord) {
            for lz in 0..CHUNK_DEPTH {
                for lx in 0..CHUNK_WIDTH {
                    let mut current_light: u8 = 15;
                    let mut first_obstructed_y = 0usize;

                    for wy in (0..CHUNK_HEIGHT).rev() {
                        let opacity = chunk.get(lx, wy, lz).light_opacity();
                        if opacity >= 15 {
                            if current_light == 15 {
                                first_obstructed_y = wy;
                            }
                            current_light = 0;
                        } else if opacity > 0 {
                            if current_light == 15 {
                                first_obstructed_y = wy;
                            }
                            current_light = current_light.saturating_sub(opacity);
                        }
                        chunk.set_sky_light(lx, wy, lz, current_light);
                    }
                    column_heights[lz][lx] = first_obstructed_y;
                }
            }
        }

        // 2. Enfileira apenas voxels iluminados adjacentes a regiões mais escuras (cavernas/saliências)
        for lz in 0..CHUNK_DEPTH {
            for lx in 0..CHUNK_WIDTH {
                let wx = base_wx + lx as i32;
                let wz = base_wz + lz as i32;
                let top_y = column_heights[lz][lx];

                for wy in (0..=top_y).rev() {
                    let light = self.get_sky_light(wx, wy as i32, wz);
                    if light <= 1 {
                        continue;
                    }
                    let has_darker_neighbor = [
                        (wx + 1, wy as i32, wz),
                        (wx - 1, wy as i32, wz),
                        (wx, wy as i32, wz + 1),
                        (wx, wy as i32, wz - 1),
                        (wx, wy as i32 - 1, wz),
                    ]
                    .iter()
                    .any(|&(nx, ny, nz)| {
                        ny >= 0
                            && !self.get_block(nx, ny, nz).is_opaque()
                            && self.get_sky_light(nx, ny, nz) + 1 < light
                    });

                    if has_darker_neighbor {
                        light_queue.push_back(IVec3::new(wx, wy as i32, wz));
                    }
                }
            }
        }

        // 3. Coleta luz das 4 bordas externas apenas se solicitado (ex: streaming dinâmico)
        if collect_external_borders {
            let borders: [(i32, i32, bool); 4] = [
                (base_wx - 1, base_wz, true),
                (base_wx + CHUNK_WIDTH as i32, base_wz, true),
                (base_wx, base_wz - 1, false),
                (base_wx, base_wz + CHUNK_DEPTH as i32, false),
            ];

            for (start_x, start_z, along_z) in borders {
                let n_coord = ChunkCoord {
                    x: start_x.div_euclid(CHUNK_WIDTH as i32),
                    z: start_z.div_euclid(CHUNK_DEPTH as i32),
                };
                if !self.chunks.contains_key(&n_coord) {
                    continue;
                }

                for i in 0..CHUNK_WIDTH as i32 {
                    let (nx, nz) = if along_z {
                        (start_x, start_z + i)
                    } else {
                        (start_x + i, start_z)
                    };
                    let in_x = if along_z {
                        if start_x < base_wx {
                            base_wx
                        } else {
                            base_wx + CHUNK_WIDTH as i32 - 1
                        }
                    } else {
                        nx
                    };
                    let in_z = if !along_z {
                        if start_z < base_wz {
                            base_wz
                        } else {
                            base_wz + CHUNK_DEPTH as i32 - 1
                        }
                    } else {
                        nz
                    };

                    for wy in 0..CHUNK_HEIGHT as i32 {
                        let ext_light = self.get_sky_light(nx, wy, nz);
                        if ext_light > 1
                            && !self.get_block(in_x, wy, in_z).is_opaque()
                            && self.get_sky_light(in_x, wy, in_z) + 1 < ext_light
                        {
                            light_queue.push_back(IVec3::new(nx, wy, nz));
                        }
                    }
                }
            }
        }
    }
}
