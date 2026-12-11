use crate::ecs::World;
use crate::voxel::{build_chunk_mesh, Chunk, ChunkCoord, VoxelWorld};

const VIEW_RADIUS: i32 = 4;

pub fn init_chunks_system(world: &mut World) {
    let seed = world.resource::<VoxelWorld>().seed;
    let mut coords = Vec::new();
    for cx in -VIEW_RADIUS..=VIEW_RADIUS {
        for cz in -VIEW_RADIUS..=VIEW_RADIUS {
            let coord = ChunkCoord { x: cx, z: cz };
            let mut chunk = Chunk::new(coord);
            chunk.generate_terrain(seed);
            world
                .resource_mut::<VoxelWorld>()
                .chunk_data
                .insert(coord, chunk);
            coords.push(coord);
        }
    }

    for coord in coords {
        let entity = world.spawn();
        world.insert_component(entity, coord);
        world
            .resource_mut::<VoxelWorld>()
            .chunks
            .insert(coord, entity);
    }
}

pub fn rebuild_dirty_chunks_system(world: &mut World) {
    let dirty_coords: Vec<ChunkCoord> = world
        .resource::<VoxelWorld>()
        .chunk_data
        .iter()
        .filter_map(|(&coord, chunk)| if chunk.dirty { Some(coord) } else { None })
        .collect();

    if dirty_coords.is_empty() {
        return;
    }

    let mut built = Vec::with_capacity(dirty_coords.len());
    {
        let voxel_world = world.resource::<VoxelWorld>();
        for &coord in &dirty_coords {
            let chunk = &voxel_world.chunk_data[&coord];
            let entity = voxel_world.chunks[&coord];
            let mesh = build_chunk_mesh(chunk, voxel_world);
            built.push((coord, entity, mesh));
        }
    }

    for (coord, entity, mesh) in built {
        world.insert_component(entity, mesh);
        if let Some(chunk) = world
            .resource_mut::<VoxelWorld>()
            .chunk_data
            .get_mut(&coord)
        {
            chunk.dirty = false;
        }
    }
}
