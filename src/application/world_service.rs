use crate::domain::block::BlockId;
use crate::domain::chunk::{Chunk, ChunkCoord, CHUNK_DEPTH, CHUNK_HEIGHT, CHUNK_WIDTH};
use crate::domain::ports::{TerrainGenerator, WorldAccess};
use glam::{IVec3, Vec3};
use std::collections::{HashMap, VecDeque};

const NEIGHBOR_DIRS: [IVec3; 6] = [
    IVec3::new(1, 0, 0),
    IVec3::new(-1, 0, 0),
    IVec3::new(0, 1, 0),
    IVec3::new(0, -1, 0),
    IVec3::new(0, 0, 1),
    IVec3::new(0, 0, -1),
];

pub struct WorldService<G: TerrainGenerator> {
    chunks: HashMap<ChunkCoord, Chunk>,
    generator: G,
    render_distance: i32,
}

impl<G: TerrainGenerator> WorldService<G> {
    pub fn new(generator: G, render_distance: i32) -> Self {
        Self {
            chunks: HashMap::new(),
            generator,
            render_distance,
        }
    }

    /// Reinicializa o mundo com um novo gerador, esvaziando os chunks na RAM e retornando
    /// suas coordenadas para limpeza na GPU via `remove_chunk_mesh`.
    pub fn reset_with_generator(&mut self, generator: G) -> Vec<ChunkCoord> {
        let removed_coords = self.clear_chunks();
        self.generator = generator;
        removed_coords
    }

    /// Remove todos os chunks carregados sem substituir o gerador atual.
    pub fn clear_chunks(&mut self) -> Vec<ChunkCoord> {
        self.chunks.drain().map(|(coord, _)| coord).collect()
    }

    #[inline]
    pub fn generator(&self) -> &G {
        &self.generator
    }

    #[inline]
    pub fn loaded_chunk_count(&self) -> usize {
        self.chunks.len()
    }

    pub fn world_to_chunk_coord(pos: Vec3) -> ChunkCoord {
        ChunkCoord {
            x: (pos.x / CHUNK_WIDTH as f32).floor() as i32,
            z: (pos.z / CHUNK_DEPTH as f32).floor() as i32,
        }
    }

    #[inline]
    fn split_world_coord(wx: i32, wz: i32) -> (ChunkCoord, usize, usize) {
        let coord = ChunkCoord {
            x: wx.div_euclid(CHUNK_WIDTH as i32),
            z: wz.div_euclid(CHUNK_DEPTH as i32),
        };
        let lx = wx.rem_euclid(CHUNK_WIDTH as i32) as usize;
        let lz = wz.rem_euclid(CHUNK_DEPTH as i32) as usize;
        (coord, lx, lz)
    }

    #[inline]
    fn push_unique_coord(list: &mut Vec<ChunkCoord>, coord: ChunkCoord) {
        if !list.contains(&coord) {
            list.push(coord);
        }
    }

    /// Atualiza o skylight de um voxel sem disparar `mark_neighbors_dirty` repetidamente.
    /// Registra o chunk afetado em `touched_chunks` para marcação única ao final do passe.
    #[inline]
    fn set_sky_light_tracked(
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

    fn flush_touched_chunks(&mut self, touched_chunks: &[ChunkCoord]) {
        for coord in touched_chunks {
            if let Some(chunk) = self.chunks.get_mut(coord) {
                chunk.dirty = true;
            }
        }
    }

    fn mark_neighbors_dirty_at(&mut self, coord: ChunkCoord, local: Option<(usize, usize)>) {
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

    /// Preenche a coluna vertical de skylight de um chunk e coleta apenas os pontos
    /// com gradiente horizontal/vertical para o BFS, evitando enfileirar o céu aberto inteiro.
    fn fill_vertical_skylight_and_seed_queue(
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

                // Verifica abaixo do ponto de obstrução onde existem bolsos escuros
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

    fn initialize_chunk_skylight(&mut self, coord: ChunkCoord, mark_neighbors: bool) {
        let mut queue = VecDeque::with_capacity(256);
        self.fill_vertical_skylight_and_seed_queue(coord, &mut queue, mark_neighbors);
        self.propagate_sky_light_bfs(queue, mark_neighbors);
    }

    /// Espalha luz solar com decaimento `-1` por passo.
    /// Quando `mark_dirty` é `false`, não suja vizinhos durante pré-carregamento em lote.
    fn propagate_sky_light_bfs(&mut self, mut queue: VecDeque<IVec3>, mark_dirty: bool) {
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

    /// Recalcula a skylight localmente após alteração de um bloco em `(wx, wy, wz)`.
    fn update_skylight_on_block_change(&mut self, wx: i32, wy: i32, wz: i32, new_block: BlockId) {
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

    /// Gera no máximo 1 chunk novo por frame ao redor do jogador para evitar engasgos.
    pub fn update_around(&mut self, player_pos: Vec3) -> (Vec<ChunkCoord>, Vec<ChunkCoord>) {
        let center = Self::world_to_chunk_coord(player_pos);
        let mut newly_generated = Vec::new();

        // Busca em anéis concêntricos (do mais próximo ao jogador para o mais distante)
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

        // Calcula colunas verticais de todos os novos chunks e acumula uma fila BFS única
        let mut batch_queue = VecDeque::with_capacity(inserted.len() * 128);
        for &coord in &inserted {
            self.fill_vertical_skylight_and_seed_queue(coord, &mut batch_queue, false);
        }
        self.propagate_sky_light_bfs(batch_queue, false);

        for chunk in self.chunks.values_mut() {
            chunk.dirty = true;
        }
    }

    /// Retira até `max_chunks` chunks sujos para remeshing amortizado por frame.
    /// Passe `usize::MAX` durante carregamento inicial/reset para enviar todos de uma vez.
    pub fn take_dirty_chunks_budget(&mut self, max_chunks: usize) -> Vec<ChunkCoord> {
        let mut result = Vec::with_capacity(max_chunks.min(16));
        for (coord, chunk) in self.chunks.iter_mut() {
            if result.len() >= max_chunks {
                break;
            }
            if chunk.dirty {
                chunk.dirty = false;
                result.push(*coord);
            }
        }
        result
    }

    pub fn take_dirty_chunks(&mut self) -> Vec<ChunkCoord> {
        self.take_dirty_chunks_budget(usize::MAX)
    }

    pub fn get_chunk(&self, coord: ChunkCoord) -> Option<&Chunk> {
        self.chunks.get(&coord)
    }
}

impl<G: TerrainGenerator> WorldAccess for WorldService<G> {
    fn get_block(&self, wx: i32, wy: i32, wz: i32) -> BlockId {
        if wy < 0 || wy >= CHUNK_HEIGHT as i32 {
            return BlockId::Air;
        }
        let (coord, lx, lz) = Self::split_world_coord(wx, wz);
        self.chunks
            .get(&coord)
            .map_or(BlockId::Air, |c| c.get(lx, wy as usize, lz))
    }

    fn set_block(&mut self, wx: i32, wy: i32, wz: i32, block: BlockId) -> bool {
        if wy < 0 || wy >= CHUNK_HEIGHT as i32 {
            return false;
        }
        let (coord, lx, lz) = Self::split_world_coord(wx, wz);
        if let Some(chunk) = self.chunks.get_mut(&coord) {
            let old_block = chunk.get(lx, wy as usize, lz);
            if old_block == block {
                return true;
            }
            chunk.set(lx, wy as usize, lz, block);
            self.mark_neighbors_dirty_at(coord, Some((lx, lz)));
            self.update_skylight_on_block_change(wx, wy, wz, block);
            true
        } else {
            false
        }
    }

    fn get_sky_light(&self, wx: i32, wy: i32, wz: i32) -> u8 {
        if wy >= CHUNK_HEIGHT as i32 {
            return 15;
        }
        if wy < 0 {
            return 0;
        }
        let (coord, lx, lz) = Self::split_world_coord(wx, wz);
        self.chunks
            .get(&coord)
            .map_or(15, |c| c.get_sky_light(lx, wy as usize, lz))
    }
}
