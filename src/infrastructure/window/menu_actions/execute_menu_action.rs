use super::{reset_world_session, MenuActionContext};
use crate::infrastructure::ui_menu::MenuAction;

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
                    ctx.ecs_world,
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
                        ctx.ecs_world,
                        ctx.launch_config.seed,
                    );
                }
            }
            ctx.session.close_active_ui();
            *ctx.damage_flash = 0.0;
            ctx.game_state.start_world();
            (ctx.sync_cursor)(
                ctx.window,
                *ctx.game_state,
                ctx.session.active_overlay,
                ctx.last_cursor,
            );
        }
        MenuAction::ResumeGame => {
            if ctx.game_state.toggle_pause() {
                (ctx.sync_cursor)(
                    ctx.window,
                    *ctx.game_state,
                    ctx.session.active_overlay,
                    ctx.last_cursor,
                );
            }
        }
        MenuAction::RespawnPlayer => {
            if ctx.game_state.respawn() {
                ctx.session.respawn();
                ctx.session.close_active_ui();
                *ctx.damage_flash = 0.0;
                (ctx.sync_cursor)(
                    ctx.window,
                    *ctx.game_state,
                    ctx.session.active_overlay,
                    ctx.last_cursor,
                );
            }
        }
        MenuAction::QuitToMenu => {
            if ctx.game_state.return_to_main_menu() {
                ctx.session.close_active_ui();
                *ctx.damage_flash = 0.0;
                *ctx.panoramic_time = 0.0;
                ctx.seed_field_state.is_focused = true;

                unsafe {
                    reset_world_session(
                        ctx.gl,
                        ctx.renderer,
                        ctx.world,
                        ctx.session,
                        ctx.ecs_world,
                        ctx.launch_config.seed,
                    );
                }

                (ctx.sync_cursor)(
                    ctx.window,
                    *ctx.game_state,
                    ctx.session.active_overlay,
                    ctx.last_cursor,
                );
            }
        }
        MenuAction::ExitApp => {
            ctx.window.set_should_close(true);
        }
    }
}
