use crate::voxel::block::BlockId;
use crate::voxel::chunk::CHUNK_VOLUME;
use std::sync::Mutex;

/// Buffer reutilizável para dados volumétricos de um chunk, evitando alocações na heap.
pub struct PooledChunkData {
    pub blocks: Box<[BlockId; CHUNK_VOLUME]>,
    pub light: Box<[u8; CHUNK_VOLUME]>,
}

impl PooledChunkData {
    pub fn new() -> Self {
        Self {
            blocks: vec![BlockId::Air; CHUNK_VOLUME]
                .into_boxed_slice()
                .try_into()
                .unwrap(),
            light: vec![0u8; CHUNK_VOLUME]
                .into_boxed_slice()
                .try_into()
                .unwrap(),
        }
    }

    #[inline]
    pub fn reset(&mut self) {
        self.blocks.fill(BlockId::Air);
        self.light.fill(0);
    }
}

/// Pool thread-safe de buffers de voxel e malhas intermediárias.
pub struct ResourcePool {
    chunk_buffers: Mutex<Vec<PooledChunkData>>,
    mesh_buffers: Mutex<Vec<Vec<u8>>>, // Genérico para bytes de vértices/índices
    max_pooled_chunks: usize,
}

impl ResourcePool {
    pub fn new(initial_capacity: usize, max_pooled_chunks: usize) -> Self {
        let mut chunks = Vec::with_capacity(initial_capacity);
        for _ in 0..initial_capacity {
            chunks.push(PooledChunkData::new());
        }

        let mut meshes = Vec::with_capacity(initial_capacity * 2);
        for _ in 0..(initial_capacity * 2) {
            meshes.push(Vec::with_capacity(64 * 1024)); // Pré-aloca 64 KB por buffer de malha
        }

        Self {
            chunk_buffers: Mutex::new(chunks),
            mesh_buffers: Mutex::new(meshes),
            max_pooled_chunks,
        }
    }

    /// Obtém um buffer limpo do pool ou aloca um novo apenas se o pool estiver vazio.
    pub fn acquire_chunk_data(&self) -> PooledChunkData {
        if let Ok(mut pool) = self.chunk_buffers.lock() {
            if let Some(mut data) = pool.pop() {
                data.reset();
                return data;
            }
        }
        PooledChunkData::new()
    }

    /// Devolve um buffer de chunk descarregado para reuso futuro.
    pub fn release_chunk_data(&self, data: PooledChunkData) {
        if let Ok(mut pool) = self.chunk_buffers.lock() {
            if pool.len() < self.max_pooled_chunks {
                pool.push(data);
            }
        }
    }

    /// Obtém um `Vec` com capacidade pré-aquecida para geração de malha (greedy meshing).
    pub fn acquire_mesh_scratch(&self) -> Vec<u8> {
        if let Ok(mut pool) = self.mesh_buffers.lock() {
            if let Some(mut buf) = pool.pop() {
                buf.clear();
                return buf;
            }
        }
        Vec::with_capacity(64 * 1024)
    }

    /// Devolve o buffer de malha após o upload para a GPU.
    pub fn release_mesh_scratch(&self, mut buf: Vec<u8>) {
        if let Ok(mut pool) = self.mesh_buffers.lock() {
            if pool.len() < self.max_pooled_chunks * 2 && buf.capacity() <= 512 * 1024 {
                buf.clear();
                pool.push(buf);
            }
        }
    }
}
