use glam::Vec3;

use super::sync_world_meshes_to_gpu;
use crate::application::session::WorldSession;
use crate::application::world_service::WorldService;
use crate::ecs::World;
use crate::infrastructure::procedural_generator::ProceduralWorldGenerator;
use crate::infrastructure::renderer::GlRenderer;

/// Reinicia o gerador procedural, reseta a `WorldSession` via `WorldSession::reset(...)`
/// e sincroniza os chunks pré-carregados com a GPU.
pub unsafe fn reset_world_session(
    gl: &glow::Context,
    renderer: &mut GlRenderer,
    world: &mut WorldService<ProceduralWorldGenerator>,
    session: &mut WorldSession,
    ecs_world: &mut World,
    seed: u64,
) {
    let generator = ProceduralWorldGenerator::new(seed);
    let spawn_pos = Vec3::new(0.5, generator.surface_height_at(0, 0), 0.5);
    let pig_pos = Vec3::new(4.5, generator.surface_height_at(4, 4), 4.5);
    let sheep_pos = Vec3::new(-5.5, generator.surface_height_at(-6, 3), 3.5);
    let zombie_pos = Vec3::new(10.5, generator.surface_height_at(10, -8), -8.5);

    crate::ecs::commands::reset_ecs_world_entities(ecs_world, seed, pig_pos, sheep_pos);
    let removed_coords = world.reset_with_generator(generator);
    session.reset(seed, spawn_pos, pig_pos, sheep_pos, zombie_pos);

    // Raio 3 (7x7 = 49 chunks) reduz em ~40% o tempo de reset; o restante carrega suavemente em background
    world.preload_around(session.player.position, 3);
    sync_world_meshes_to_gpu(gl, renderer, world, removed_coords);
}
