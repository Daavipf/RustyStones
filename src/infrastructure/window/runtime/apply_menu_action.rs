use super::AppRuntime;
use crate::infrastructure::ui_menu::MenuAction;
use crate::infrastructure::window::menu_actions::{execute_menu_action, MenuActionContext};
use crate::infrastructure::window::sync_cursor_mode;

impl AppRuntime {
    pub(super) fn apply_menu_action(&mut self, action: MenuAction) {
        let mut ctx = MenuActionContext {
            gl: &self.gl,
            window: &mut self.window,
            renderer: &mut self.renderer,
            world: &mut self.world,
            session: &mut self.session,
            game_state: &mut self.game_state,
            launch_config: &mut self.launch_config,
            seed_field_state: &mut self.seed_field_state,
            inventory_open: &mut self.inventory_open,
            damage_flash: &mut self.damage_flash,
            panoramic_time: &mut self.panoramic_time,
            last_cursor: &mut self.last_cursor,
            sync_cursor: sync_cursor_mode,
        };

        execute_menu_action(action, &mut ctx);
    }
}
