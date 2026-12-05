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
    fn set_sky_light_raw(&mut self, wx: i32, wy: i32, wz: i32, level: u8) -> bool {
        if wy < 0 || wy >= CHUNK_HEIGHT as i32 {
            return false;
        }
        let (coord, lx, lz) = Self::split_world_coord(wx, wz);
        if let Some(chunk) = self.chunks.get_mut(&coord) {
            if chunk.get_sky_light(lx, wy as usize, lz) != level {
                chunk.set_sky_light(lx, wy as usize, lz, level);
                chunk.dirty = true;
                self.mark_neighbors_dirty_at(coord, Some((lx, lz)));
                return true;
            }
        }
        false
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

    /// Calcula a coluna vertical de luz solar de um chunk recém-gerado e propaga
    /// lateralmente via BFS (incluindo luz vinda de chunks vizinhos já carregados).
    fn initialize_chunk_skylight(&mut self, coord: ChunkCoord) {
        let base_wx = coord.x * CHUNK_WIDTH as i32;
        let base_wz = coord.z * CHUNK_DEPTH as i32;
        let mut light_queue = VecDeque::with_capacity(CHUNK_WIDTH * CHUNK_DEPTH * 8);

        for lz in 0..CHUNK_DEPTH {
            for lx in 0..CHUNK_WIDTH {
                let wx = base_wx + lx as i32;
                let wz = base_wz + lz as i32;
                let mut current_light: u8 = 15;

                for wy in (0..CHUNK_HEIGHT as i32).rev() {
                    let block = self.get_block(wx, wy, wz);
                    let opacity = block.light_opacity();

                    if opacity >= 15 {
                        current_light = 0;
                    } else if opacity > 0 {
                        current_light = current_light.saturating_sub(opacity);
                    }

                    if let Some(chunk) = self.chunks.get_mut(&coord) {
                        chunk.set_sky_light(lx, wy as usize, lz, current_light);
                    }

                    if current_light > 0 {
                        light_queue.push_back(IVec3::new(wx, wy, wz));
                    }
                }

                // Coleta luz de chunks vizinhos nas 4 bordas do chunk recém-gerado
                let border_neighbors = [
                    (lx == 0, IVec3::new(wx - 1, 0, wz)),
                    (lx == CHUNK_WIDTH - 1, IVec3::new(wx + 1, 0, wz)),
                    (lz == 0, IVec3::new(wx, 0, wz - 1)),
                    (lz == CHUNK_DEPTH - 1, IVec3::new(wx, 0, wz + 1)),
                ];

                for (is_border, n_base) in border_neighbors {
                    if !is_border {
                        continue;
                    }
                    let n_coord = ChunkCoord {
                        x: n_base.x.div_euclid(CHUNK_WIDTH as i32),
                        z: n_base.z.div_euclid(CHUNK_DEPTH as i32),
                    };
                    if !self.chunks.contains_key(&n_coord) {
                        continue;
                    }
                    for wy in 0..CHUNK_HEIGHT as i32 {
                        let n_light = self.get_sky_light(n_base.x, wy, n_base.z);
                        if n_light > 1 {
                            light_queue.push_back(IVec3::new(n_base.x, wy, n_base.z));
                        }
                    }
                }
            }
        }

        self.propagate_sky_light_bfs(light_queue);
    }

    /// Espalha luz solar a partir das posições enfileiradas com decaimento `-1` por passo
    /// (mais a opacidade do bloco destino). Atravessa fronteiras entre chunks carregados.
    fn propagate_sky_light_bfs(&mut self, mut queue: VecDeque<IVec3>) {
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

                let target_block = self.get_block(next.x, next.y, next.z);
                let opacity = target_block.light_opacity();
                if opacity >= 15 {
                    continue;
                }

                // Luz solar direta descendo sem obstrução mantém nível 15
                let step_decay = if dir.y == -1 && current_light == 15 && opacity == 0 {
                    0
                } else {
                    1 + opacity
                };

                let candidate_light = current_light.saturating_sub(step_decay);
                let existing_light = self.get_sky_light(next.x, next.y, next.z);

                if candidate_light > existing_light {
                    self.set_sky_light_raw(next.x, next.y, next.z, candidate_light);
                    if candidate_light > 1 {
                        queue.push_back(next);
                    }
                }
            }
        }
    }

    /// Recalcula a skylight localmente após alteração de um bloco em `(wx, wy, wz)`.
    fn update_skylight_on_block_change(&mut self, wx: i32, wy: i32, wz: i32, new_block: BlockId) {
        let old_light = self.get_sky_light(wx, wy, wz);
        let new_opacity = new_block.light_opacity();

        let mut remove_queue: VecDeque<(IVec3, u8)> = VecDeque::new();
        let mut add_queue: VecDeque<IVec3> = VecDeque::new();

        // 1. Se o novo bloco bloqueia ou reduz a luz existente, remove a luz antiga em cascata
        if old_light > 0 && new_opacity > 0 {
            self.set_sky_light_raw(wx, wy, wz, 0);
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

                // Remove se a luz do vizinho era derivada deste voxel (menor que prev_level,
                // ou igual a 15 diretamente abaixo de uma coluna solar bloqueada)
                let was_fed_by_pos = neighbor_light < prev_level
                    || (dir.y == -1 && prev_level == 15 && neighbor_light == 15);

                if was_fed_by_pos {
                    self.set_sky_light_raw(next.x, next.y, next.z, 0);
                    remove_queue.push_back((next, neighbor_light));
                } else {
                    // Fronteira iluminada por outra fonte: re-enfileira para preencher o vazio
                    add_queue.push_back(next);
                }
            }
        }

        // 2. Se o bloco passou a permitir passagem de luz (ex: bloco quebrado -> Air/Leaves),
        // calcula a luz recebida do topo ou dos 6 vizinhos e inicia o BFS de preenchimento.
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
                self.set_sky_light_raw(wx, wy, wz, best_incoming);
                add_queue.push_back(IVec3::new(wx, wy, wz));
            }
        }

        self.propagate_sky_light_bfs(add_queue);
    }

    pub fn update_around(&mut self, player_pos: Vec3) -> (Vec<ChunkCoord>, Vec<ChunkCoord>) {
        let center = Self::world_to_chunk_coord(player_pos);
        let mut newly_generated = Vec::new();

        'outer: for dz in -self.render_distance..=self.render_distance {
            for dx in -self.render_distance..=self.render_distance {
                let coord = ChunkCoord {
                    x: center.x + dx,
                    z: center.z + dz,
                };
                if !self.chunks.contains_key(&coord) {
                    let mut chunk = Chunk::new(coord);
                    self.generator.generate(&mut chunk);
                    self.chunks.insert(coord, chunk);
                    self.initialize_chunk_skylight(coord);
                    newly_generated.push(coord);
                    self.mark_neighbors_dirty_at(coord, None);

                    if newly_generated.len() >= 2 {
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

        for coord in inserted {
            self.initialize_chunk_skylight(coord);
        }

        for chunk in self.chunks.values_mut() {
            chunk.dirty = true;
        }
    }

    pub fn take_dirty_chunks(&mut self) -> Vec<ChunkCoord> {
        self.chunks
            .iter_mut()
            .filter_map(|(coord, chunk)| {
                if chunk.dirty {
                    chunk.dirty = false;
                    Some(*coord)
                } else {
                    None
                }
            })
            .collect()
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
