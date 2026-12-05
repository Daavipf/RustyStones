use super::block::BlockId;
use super::chunk::{Chunk, ChunkCoord};

pub trait WorldAccess {
    fn get_block(&self, wx: i32, wy: i32, wz: i32) -> BlockId;
    fn set_block(&mut self, wx: i32, wy: i32, wz: i32, block: BlockId) -> bool;
    fn get_sky_light(&self, wx: i32, wy: i32, wz: i32) -> u8;
}

pub trait TerrainGenerator {
    fn generate(&self, chunk: &mut Chunk);
}

#[derive(Debug, Default, Clone)]
pub struct InputState {
    pub forward: f32,
    pub right: f32,
    pub jump: bool,
    pub sneak: bool,
    pub sprint: bool,
    pub mouse_delta_x: f32,
    pub mouse_delta_y: f32,
    pub primary_action: bool,   // Clique esquerdo
    pub secondary_action: bool, // Clique direito (disparo único)
    pub secondary_held: bool,   // Botão direito mantido pressionado (comer)
}

pub trait ChunkStorage {
    fn get_chunk(&self, coord: ChunkCoord) -> Option<&Chunk>;
    fn insert_chunk(&mut self, chunk: Chunk);
    fn contains_chunk(&self, coord: ChunkCoord) -> bool;
}
