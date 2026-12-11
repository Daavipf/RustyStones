pub mod block;
pub mod chunk;
pub mod lighting;
pub mod mesher;
pub mod pathfinding;
pub mod raycast;
pub mod world;
pub mod worldgen;

pub use block::{BlockDef, BlockId, BLOCK_DEFS};
pub use chunk::{Chunk, ChunkCoord, ChunkStage, CHUNK_HEIGHT, CHUNK_SIZE};
pub use lighting::{compute_vertex_light, MAX_SKYLIGHT};
pub use mesher::build_chunk_mesh;
pub use pathfinding::{find_voxel_path, is_walkable_cell, snap_to_walkable_y};
pub use raycast::{raycast_voxel, RaycastHit};
pub use world::VoxelWorld;
pub use worldgen::{WorldGenConfig, WorldGenContext, WorldGenPipeline};
