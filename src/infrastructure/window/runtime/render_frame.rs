use glam::IVec3;
use glfw::Context;

use super::AppRuntime;
use crate::application::game_state::GameState;
use crate::infrastructure::renderer::{
    AtmosphereParams, CameraMatrices, SkyParams, UiRenderContext,
};

impl AppRuntime {
    pub(super) fn render_frame(&mut self, camera: CameraMatrices, selected_block: Option<IVec3>) {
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
        let sky = SkyParams {
            sky_vp: camera.sky_vp,
            camera_pos: camera.camera_pos,
            sun_angle: wt.sun_angle(),
            sun_dir: wt.sun_direction(),
            day_count: wt.day_count(),
            continuous_seconds: if self.game_state == GameState::MainMenu {
                self.panoramic_time as f64
            } else {
                wt.continuous_seconds()
            },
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
                camera,
                selected_block,
                self.session.block_breaker.view(),
                self.viewport_size,
                &self.session.drop_world.drops,
                &self.session.entity_world.entities,
                &self.session.player,
                self.session.inventory.selected_stack(),
                &self.world,
                atmosphere,
                sky,
                &ui_context,
            );
        }

        self.window.swap_buffers();
    }
}
