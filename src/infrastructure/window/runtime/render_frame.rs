use glam::{IVec3, Mat4};
use glfw::Context;

use super::AppRuntime;
use crate::application::game_state::GameState;
use crate::infrastructure::renderer::{AtmosphereParams, UiRenderContext};

impl AppRuntime {
    pub(super) fn render_frame(&mut self, mvp: Mat4, selected_block: Option<IVec3>) {
        let debug_info = if self.debug_overlay_open && self.game_state == GameState::Playing {
            Some(&self.debug_info)
        } else {
            None
        };

        let wt = &self.session.world_time;
        let atmosphere = AtmosphereParams {
            daylight: wt.sun_intensity(),
            sky_color: wt.sky_color(),
            fog_color: wt.fog_color(),
        };

        let ui_context = UiRenderContext {
            game_state: self.game_state,
            inventory: &self.session.inventory,
            crafting: &self.session.crafting,
            active_overlay: self.session.active_overlay,
            inventory_open: self.session.is_ui_open(),
            cursor_pos: self.cursor_screen_pos,
            hud_debug_text: &self.hud_text,
            debug_info,
            health: self.session.player.health.current,
            hunger: self.session.player.hunger,
            eat_progress: Some(self.session.player.eat_progress()),
            damage_flash: self.damage_flash,
            launch_config: &self.launch_config,
            seed_field_state: &self.seed_field_state,
        };

        unsafe {
            self.renderer.render(
                &self.gl,
                mvp,
                selected_block,
                self.viewport_size,
                &self.session.drop_world.drops,
                &self.session.entity_world.entities,
                &self.session.player,
                self.session.inventory.selected_stack(),
                &self.world,
                atmosphere,
                &ui_context,
            );
        }

        self.window.swap_buffers();
    }
}
