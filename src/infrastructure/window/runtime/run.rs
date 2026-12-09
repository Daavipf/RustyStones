use super::AppRuntime;
use crate::application::game_state::GameState;

impl AppRuntime {
    /// Executa o loop principal da aplicação.
    pub fn run(&mut self) {
        while !self.window.should_close() {
            let dt = self.advance_timers();
            let (input, pending_action) = self.poll_events();

            if let Some(action) = pending_action {
                self.apply_menu_action(action);
            }

            if self.game_state == GameState::MainMenu {
                self.seed_field_state.update(dt);
                self.panoramic_time += dt;
            }

            let selected_block = self.tick_gameplay(dt, &input);
            let camera = self.compute_camera();
            self.render_frame(camera, selected_block);
        }
    }
}
