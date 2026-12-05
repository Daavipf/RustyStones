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
        for dz in -radius..=radius {
            for dx in -radius..=radius {
                let coord = ChunkCoord {
                    x: center.x + dx,
                    z: center.z + dz,
                };
                self.chunks.entry(coord).or_insert_with(|| {
                    let mut chunk = Chunk::new(coord);
                    self.generator.generate(&mut chunk);
                    chunk
                });
            }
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
            chunk.set(lx, wy as usize, lz, block);
            self.mark_neighbors_dirty_at(coord, Some((lx, lz)));
            true
        } else {
            false
        }
    }
}
