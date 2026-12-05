use crate::domain::block::BlockId;
use crate::domain::chunk::{Chunk, ChunkCoord, CHUNK_DEPTH, CHUNK_HEIGHT, CHUNK_WIDTH};
use crate::domain::ports::{TerrainGenerator, WorldAccess};
use glam::Vec3;
use std::collections::HashMap;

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

    /// Reinicializa o mundo com um novo gerador (ex: nova seed ao iniciar pelo MainMenu),
    /// esvaziando todos os chunks carregados na RAM e retornando suas coordenadas para que
    /// a camada de renderização libere os respectivos VAOs/VBOs/EBOs na GPU via `remove_chunk_mesh`.
    pub fn reset_with_generator(&mut self, generator: G) -> Vec<ChunkCoord> {
        let removed_coords: Vec<ChunkCoord> = self.chunks.drain().map(|(coord, _)| coord).collect();
        self.generator = generator;
        removed_coords
    }

    /// Remove todos os chunks carregados sem substituir o gerador atual e retorna
    /// as coordenadas antigas para limpeza na GPU.
    pub fn clear_chunks(&mut self) -> Vec<ChunkCoord> {
        self.chunks.drain().map(|(coord, _)| coord).collect()
    }

    /// Retorna referência ao gerador de terreno ativo (útil para consultar spawn seguro, etc.).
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

    pub fn update_around(&mut self, player_pos: Vec3) -> (Vec<ChunkCoord>, Vec<ChunkCoord>) {
        let center = Self::world_to_chunk_coord(player_pos);
        let mut newly_generated = Vec::new();

        // Carrega chunks no raio de visão (limite de 2 por frame para evitar engasgos)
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
                    newly_generated.push(coord);

                    // Marca vizinhos para reconstrução de borda
                    for (ox, oz) in [(-1, 0), (1, 0), (0, -1), (0, 1)] {
                        if let Some(neighbor) = self.chunks.get_mut(&ChunkCoord {
                            x: coord.x + ox,
                            z: coord.z + oz,
                        }) {
                            neighbor.dirty = true;
                        }
                    }

                    if newly_generated.len() >= 2 {
                        break 'outer;
                    }
                }
            }
        }

        // Remove chunks muito distantes (Void / Economia de RAM)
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
                }
            }
        }
        // Marca todos como dirty para construir as malhas com vizinhos já existentes
        for chunk in self.chunks.values_mut() {
            chunk.dirty = true;
        }
    }

    pub fn take_dirty_chunks(&mut self) -> Vec<ChunkCoord> {
        let mut dirty = Vec::new();
        for (coord, chunk) in &mut self.chunks {
            if chunk.dirty {
                chunk.dirty = false;
                dirty.push(*coord);
            }
        }
        dirty
    }

    pub fn get_chunk(&self, coord: ChunkCoord) -> Option<&Chunk> {
        self.chunks.get(&coord)
    }
}

impl<G: TerrainGenerator> WorldAccess for WorldService<G> {
    fn get_block(&self, wx: i32, wy: i32, wz: i32) -> BlockId {
        // Abaixo de Y=0 ou acima da altura máxima é Void/Ar infinito
        if wy < 0 || wy >= CHUNK_HEIGHT as i32 {
            return BlockId::Air;
        }

        let cx = wx.div_euclid(CHUNK_WIDTH as i32);
        let cz = wz.div_euclid(CHUNK_DEPTH as i32);
        let lx = wx.rem_euclid(CHUNK_WIDTH as i32) as usize;
        let lz = wz.rem_euclid(CHUNK_DEPTH as i32) as usize;

        match self.chunks.get(&ChunkCoord { x: cx, z: cz }) {
            Some(chunk) => chunk.get(lx, wy as usize, lz),
            None => BlockId::Air,
        }
    }

    fn set_block(&mut self, wx: i32, wy: i32, wz: i32, block: BlockId) -> bool {
        if wy < 0 || wy >= CHUNK_HEIGHT as i32 {
            return false;
        }

        let cx = wx.div_euclid(CHUNK_WIDTH as i32);
        let cz = wz.div_euclid(CHUNK_DEPTH as i32);
        let lx = wx.rem_euclid(CHUNK_WIDTH as i32) as usize;
        let lz = wz.rem_euclid(CHUNK_DEPTH as i32) as usize;

        if let Some(chunk) = self.chunks.get_mut(&ChunkCoord { x: cx, z: cz }) {
            chunk.set(lx, wy as usize, lz, block);

            // Se o bloco está na borda do chunk, marca o vizinho correspondente como dirty
            if lx == 0 {
                if let Some(n) = self.chunks.get_mut(&ChunkCoord { x: cx - 1, z: cz }) {
                    n.dirty = true;
                }
            } else if lx == CHUNK_WIDTH - 1 {
                if let Some(n) = self.chunks.get_mut(&ChunkCoord { x: cx + 1, z: cz }) {
                    n.dirty = true;
                }
            }

            if lz == 0 {
                if let Some(n) = self.chunks.get_mut(&ChunkCoord { x: cx, z: cz - 1 }) {
                    n.dirty = true;
                }
            } else if lz == CHUNK_DEPTH - 1 {
                if let Some(n) = self.chunks.get_mut(&ChunkCoord { x: cx, z: cz + 1 }) {
                    n.dirty = true;
                }
            }

            true
        } else {
            false
        }
    }
}
