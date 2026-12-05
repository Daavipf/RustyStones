use glam::Vec3;

use crate::application::game_state::GameState;
use crate::application::launch_config::WorldLaunchConfig;
use crate::application::mesher::build_chunk_mesh;
use crate::application::session::WorldSession;
use crate::application::world_service::WorldService;
use crate::domain::chunk::ChunkCoord;
use crate::infrastructure::procedural_generator::ProceduralWorldGenerator;
use crate::infrastructure::renderer::GlRenderer;
use crate::infrastructure::ui_menu::{MenuAction, SeedInputFieldState};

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
            let mesh = build_chunk_mesh(chunk, world, &renderer.atlas);
            renderer.upload_chunk_mesh(gl, coord, &mesh);
        }
    }
}

/// Remove malhas descarregadas e envia todos os chunks sujos do `WorldService` para a GPU.
pub unsafe fn sync_world_meshes_to_gpu(
    gl: &glow::Context,
    renderer: &mut GlRenderer,
    world: &mut WorldService<ProceduralWorldGenerator>,
    unloaded_coords: impl IntoIterator<Item = ChunkCoord>,
) {
    sync_world_meshes_budget(gl, renderer, world, unloaded_coords, usize::MAX);
}

/// Reinicia o gerador procedural, reseta a `WorldSession` via `WorldSession::reset(...)`
/// e sincroniza os chunks pré-carregados com a GPU.
pub unsafe fn reset_world_session(
    gl: &glow::Context,
    renderer: &mut GlRenderer,
    world: &mut WorldService<ProceduralWorldGenerator>,
    session: &mut WorldSession,
    seed: u64,
) {
    let generator = ProceduralWorldGenerator::new(seed);
    let spawn_pos = Vec3::new(0.5, generator.surface_height_at(0, 0), 0.5);
    let pig_pos = Vec3::new(4.5, generator.surface_height_at(4, 4), 4.5);
    let sheep_pos = Vec3::new(-5.5, generator.surface_height_at(-6, 3), 3.5);
    let zombie_pos = Vec3::new(10.5, generator.surface_height_at(10, -8), -8.5);

    let removed_coords = world.reset_with_generator(generator);
    session.reset(seed, spawn_pos, pig_pos, sheep_pos, zombie_pos);

    // Raio 3 (7x7 = 49 chunks) reduz em ~40% o tempo de reset; o restante carrega suavemente em background
    world.preload_around(session.player.position, 3);
    sync_world_meshes_to_gpu(gl, renderer, world, removed_coords);
}

/// Contexto mutável para execução das ações disparadas pelos menus de UI.
pub struct MenuActionContext<'a> {
    pub gl: &'a glow::Context,
    pub window: &'a mut glfw::PWindow,
    pub renderer: &'a mut GlRenderer,
    pub world: &'a mut WorldService<ProceduralWorldGenerator>,
    pub session: &'a mut WorldSession,
    pub game_state: &'a mut GameState,
    pub launch_config: &'a mut WorldLaunchConfig,
    pub seed_field_state: &'a mut SeedInputFieldState,
    pub inventory_open: &'a mut bool,
    pub damage_flash: &'a mut f32,
    pub panoramic_time: &'a mut f32,
    pub last_cursor: &'a mut Option<(f64, f64)>,
    pub sync_cursor: fn(&mut glfw::PWindow, GameState, bool, &mut Option<(f64, f64)>),
}

/// Executa a `MenuAction` pendente selecionada pelo jogador.
pub fn execute_menu_action(action: MenuAction, ctx: &mut MenuActionContext<'_>) {
    match action {
        MenuAction::RandomizeSeed => {
            ctx.launch_config.randomize_seed();
            unsafe {
                reset_world_session(
                    ctx.gl,
                    ctx.renderer,
                    ctx.world,
                    ctx.session,
                    ctx.launch_config.seed,
                );
            }
            *ctx.panoramic_time = 0.0;
        }
        MenuAction::StartWorld => {
            // Só regera o mundo se a seed mudou em relação ao preview panorâmico já carregado
            if ctx.world.generator().seed() != ctx.launch_config.seed
                || ctx.world.loaded_chunk_count() == 0
            {
                unsafe {
                    reset_world_session(
                        ctx.gl,
                        ctx.renderer,
                        ctx.world,
                        ctx.session,
                        ctx.launch_config.seed,
                    );
                }
            }
            *ctx.inventory_open = false;
            *ctx.damage_flash = 0.0;
            ctx.game_state.start_world();
            (ctx.sync_cursor)(
                ctx.window,
                *ctx.game_state,
                *ctx.inventory_open,
                ctx.last_cursor,
            );
        }
        MenuAction::ResumeGame => {
            if ctx.game_state.toggle_pause() {
                (ctx.sync_cursor)(
                    ctx.window,
                    *ctx.game_state,
                    *ctx.inventory_open,
                    ctx.last_cursor,
                );
            }
        }
        MenuAction::RespawnPlayer => {
            if ctx.game_state.respawn() {
                ctx.session.respawn();
                *ctx.inventory_open = false;
                *ctx.damage_flash = 0.0;
                (ctx.sync_cursor)(
                    ctx.window,
                    *ctx.game_state,
                    *ctx.inventory_open,
                    ctx.last_cursor,
                );
            }
        }
        MenuAction::QuitToMenu => {
            if ctx.game_state.return_to_main_menu() {
                *ctx.inventory_open = false;
                *ctx.damage_flash = 0.0;
                *ctx.panoramic_time = 0.0;
                ctx.seed_field_state.is_focused = true;

                unsafe {
                    reset_world_session(
                        ctx.gl,
                        ctx.renderer,
                        ctx.world,
                        ctx.session,
                        ctx.launch_config.seed,
                    );
                }

                (ctx.sync_cursor)(
                    ctx.window,
                    *ctx.game_state,
                    *ctx.inventory_open,
                    ctx.last_cursor,
                );
            }
        }
        MenuAction::ExitApp => {
            ctx.window.set_should_close(true);
        }
    }
}
