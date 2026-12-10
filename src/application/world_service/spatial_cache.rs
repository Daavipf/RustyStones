// src/application/world_service/spatial_cache.rs
use crate::domain::chunk::{Chunk, ChunkCoord};

pub const CACHE_DIM: usize = 32;
const CACHE_MASK: i32 = (CACHE_DIM as i32) - 1;
pub const CACHE_LEN: usize = CACHE_DIM * CACHE_DIM;

/// Cache espacial 2D de acesso direto O(1) (sem hashing) indexado por `(cx & 31, cz & 31)`.
/// Armazena `Box<Chunk>` para estabilidade de endereço e tamanho compacto de slot (16 bytes).
pub struct ChunkSpatialCache {
    slots: Box<[Option<(ChunkCoord, Box<Chunk>)>; CACHE_LEN]>,
    count: usize,
}

impl Default for ChunkSpatialCache {
    fn default() -> Self {
        Self::new()
    }
}

impl ChunkSpatialCache {
    pub fn new() -> Self {
        let vec: Vec<Option<(ChunkCoord, Box<Chunk>)>> = (0..CACHE_LEN).map(|_| None).collect();
        let slots = vec
            .into_boxed_slice()
            .try_into()
            .unwrap_or_else(|_| unreachable!());
        Self { slots, count: 0 }
    }

    #[inline]
    const fn slot_index(coord: ChunkCoord) -> usize {
        let sx = (coord.x & CACHE_MASK) as usize;
        let sz = (coord.z & CACHE_MASK) as usize;
        sz * CACHE_DIM + sx
    }

    #[inline]
    pub fn get(&self, coord: ChunkCoord) -> Option<&Chunk> {
        let idx = Self::slot_index(coord);
        if let Some((stored_coord, chunk)) = &self.slots[idx] {
            if *stored_coord == coord {
                return Some(chunk);
            }
        }
        None
    }

    #[inline]
    pub fn get_mut(&mut self, coord: ChunkCoord) -> Option<&mut Chunk> {
        let idx = Self::slot_index(coord);
        if let Some((stored_coord, chunk)) = &mut self.slots[idx] {
            if *stored_coord == coord {
                return Some(chunk);
            }
        }
        None
    }

    #[inline]
    pub fn contains(&self, coord: ChunkCoord) -> bool {
        self.get(coord).is_some()
    }

    /// Insere um chunk no slot modular. Se houver colisão fora do raio ativo, retorna o chunk despejado.
    pub fn insert(&mut self, coord: ChunkCoord, chunk: Chunk) -> Option<(ChunkCoord, Chunk)> {
        let idx = Self::slot_index(coord);
        let prev = self.slots[idx].take();
        self.slots[idx] = Some((coord, Box::new(chunk)));
        if prev.is_none() {
            self.count += 1;
        }
        prev.map(|(old_c, old_box)| (old_c, *old_box))
    }

    pub fn remove(&mut self, coord: ChunkCoord) -> Option<Chunk> {
        let idx = Self::slot_index(coord);
        if let Some((stored_coord, _)) = &self.slots[idx] {
            if *stored_coord == coord {
                self.count -= 1;
                return self.slots[idx].take().map(|(_, b)| *b);
            }
        }
        None
    }

    pub fn retain<F>(&mut self, mut keep_fn: F)
    where
        F: FnMut(ChunkCoord) -> bool,
    {
        for slot in self.slots.iter_mut() {
            let should_remove = match slot {
                Some((coord, _)) => !keep_fn(*coord),
                None => false,
            };
            if should_remove {
                *slot = None;
                self.count -= 1;
            }
        }
    }

    pub fn clear(&mut self) -> Vec<ChunkCoord> {
        let mut removed = Vec::with_capacity(self.count);
        for slot in self.slots.iter_mut() {
            if let Some((coord, _)) = slot.take() {
                removed.push(coord);
            }
        }
        self.count = 0;
        removed
    }

    #[inline]
    pub fn len(&self) -> usize {
        self.count
    }

    pub fn iter_mut(&mut self) -> impl Iterator<Item = (ChunkCoord, &mut Chunk)> {
        self.slots
            .iter_mut()
            .filter_map(|slot| slot.as_mut().map(|(c, ch)| (*c, ch.as_mut())))
    }
}
