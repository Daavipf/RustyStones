use super::AppRuntime;
use crate::domain::ports::InputState;
use crate::infrastructure::ui_menu::MenuAction;
use crate::infrastructure::window::input_handler::{
    process_window_event, sample_continuous_input, WindowInputContext,
};
use crate::infrastructure::window::sync_cursor_mode;

impl AppRuntime {
    pub(super) fn poll_events(&mut self) -> (InputState, Option<MenuAction>) {
        self.glfw.poll_events();

        let mut input = InputState::default();
        let mut pending_menu_action = None;

        let mut ctx = WindowInputContext {
            gl: &self.gl,
            window: &mut self.window,
            game_state: &mut self.game_state,
            session: &mut self.session,
            launch_config: &mut self.launch_config,
            seed_field_state: &mut self.seed_field_state,
            inventory_open: &mut self.inventory_open,
            debug_overlay_open: &mut self.debug_overlay_open,
            viewport_size: &mut self.viewport_size,
            cursor_screen_pos: &mut self.cursor_screen_pos,
            last_cursor: &mut self.last_cursor,
            sync_cursor: sync_cursor_mode,
        };

        for (_, event) in glfw::flush_messages(&self.events) {
            if let Some(action) = process_window_event(event, &mut ctx, &mut input) {
                pending_menu_action = Some(action);
            }
        }

        if self.game_state.should_simulate_gameplay() {
            sample_continuous_input(&self.window, self.inventory_open, &mut input);
        }

        (input, pending_menu_action)
    }
}
