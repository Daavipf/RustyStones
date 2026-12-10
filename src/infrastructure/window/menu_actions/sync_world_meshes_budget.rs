use crate::application::mesher::build_chunk_mesh;
use crate::application::world_service::WorldService;
use crate::domain::chunk::ChunkCoord;
use crate::infrastructure::procedural_generator::ProceduralWorldGenerator;
use crate::infrastructure::renderer::GlRenderer;

/// Remove malhas descarregadas e envia até `max_dirty_chunks` sujos para a GPU.
pub unsafe fn sync_world_meshes_budget(
    gl: &glow::Context,
    renderer: &mut GlRenderer,
    world: &mut WorldService<ProceduralWorldGenerator>,
    unloaded_coords: impl IntoIterator<Item = ChunkCoord>,
    max_dirty_chunks: usize,
) {
    for coord in unloaded_coords {
        renderer.remove_chunk_mesh(gl, coord);
    }

    for coord in world.take_dirty_chunks_budget(max_dirty_chunks) {
        if let Some(chunk) = world.get_chunk(coord) {
            let hood = world.neighborhood(coord);
            let mesh = build_chunk_mesh(chunk, &hood, world, &renderer.atlas);
            renderer.upload_chunk_mesh(gl, coord, &mesh);
        }
    }
}
