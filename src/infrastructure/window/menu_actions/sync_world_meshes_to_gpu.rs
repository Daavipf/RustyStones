use super::sync_world_meshes_budget;
use crate::application::world_service::WorldService;
use crate::domain::chunk::ChunkCoord;
use crate::infrastructure::procedural_generator::ProceduralWorldGenerator;
use crate::infrastructure::renderer::GlRenderer;

/// Remove malhas descarregadas e envia todos os chunks sujos do `WorldService` para a GPU.
pub unsafe fn sync_world_meshes_to_gpu(
    gl: &glow::Context,
    renderer: &mut GlRenderer,
    world: &mut WorldService<ProceduralWorldGenerator>,
    unloaded_coords: impl IntoIterator<Item = ChunkCoord>,
) {
    sync_world_meshes_budget(gl, renderer, world, unloaded_coords, usize::MAX);
}
