use glam::{IVec3, Vec3};

use super::AppRuntime;
use crate::application::game_state::GameState;
use crate::application::session::SecondaryActionOutcome;
use crate::domain::events::GameEvent;
use crate::domain::ports::InputState;
use crate::domain::raycast::raycast_target;
use crate::infrastructure::window::menu_actions::sync_world_meshes_budget;
use crate::infrastructure::window::sync_cursor_mode;

impl AppRuntime {
    pub(super) fn tick_gameplay(&mut self, dt: f32, input: &InputState) -> Option<IVec3> {
        if !self.game_state.should_simulate_gameplay() {
            return None;
        }

        self.damage_flash = (self.damage_flash - dt * 2.5).max(0.0);

        if self.game_state == GameState::Playing {
            self.session
                .world_time
                .update(dt, &mut self.session.game_events);
        }

        let (_, unloaded) = self.world.update_around(self.session.player.position);
        unsafe {
            sync_world_meshes_budget(&self.gl, &mut self.renderer, &mut self.world, unloaded, 2);
        }

        self.session.player.update(
            dt,
            input,
            &self.world,
            &mut self.session.inventory,
            &mut self.session.game_events,
        );
        crate::systems::mobs::step_mobs_ecs(
            &mut self.ecs_world,
            dt,
            &mut self.session.player,
            &self.world,
            &self.session.world_time,
            &mut self.session.game_events,
        );

        let mut player_died = false;
        for ev in self.session.game_events.drain() {
            match ev {
                GameEvent::PlayerDamaged { .. } => {
                    self.damage_flash = 1.0;
                }
                GameEvent::PlayerDied { .. } => {
                    player_died = true;
                }
                _ => {}
            }
        }

        if player_died {
            self.session.close_active_ui();
            if self.game_state.on_player_died() {
                sync_cursor_mode(
                    &mut self.window,
                    self.game_state,
                    self.session.active_overlay,
                    &mut self.last_cursor,
                );
            }
        }

        if self.game_state != GameState::Playing {
            return None;
        }

        let player_center = self.session.player.position + Vec3::new(0.0, 0.9, 0.0);
        crate::systems::mobs::step_mobs_ecs(
            &mut self.ecs_world,
            dt,
            &mut self.session.player,
            &self.world,
            &self.session.world_time,
            &mut self.session.game_events,
        );

        let (block_hit, ray_target) = if !self.session.is_ui_open() {
            raycast_target(
                self.session.player.raycast_origin(),
                self.session.player.look_direction(),
                6.0,
                3.8,
                &self.world,
                &self.ecs_world,
            )
        } else {
            (None, None)
        };

        if input.primary_action {
            self.session.player.trigger_arm_swing();
            self.session
                .handle_primary_action(&mut self.ecs_world, ray_target);
        } else if input.secondary_action {
            match self
                .session
                .handle_secondary_action(&mut self.world, block_hit)
            {
                SecondaryActionOutcome::OpenWorkstation(_) => {
                    sync_cursor_mode(
                        &mut self.window,
                        self.game_state,
                        self.session.active_overlay,
                        &mut self.last_cursor,
                    );
                }
                SecondaryActionOutcome::PlacedBlock => {
                    self.session.player.trigger_arm_swing();
                }
                SecondaryActionOutcome::None => {}
            }
        }

        // Quebra progressiva: o clique inicial (`primary_action`) também conta como "segurando"
        // para que blocos de dureza 0 quebrem mesmo num toque mais curto que um frame.
        // Quebra progressiva
        let mining = self.session.update_block_breaking(
            &mut self.world,
            dt,
            input.primary_held || input.primary_action,
            ray_target,
        );
        if mining && self.session.player.arm_swing_timer <= 0.0 {
            self.session.player.trigger_arm_swing();
        }

        // Drena todos os drops gerados neste frame (quebra de blocos, fechamento de UI, etc.)
        for (item, count, pos) in self.session.pending_drops.drain(..) {
            let counter = if let Some(spawner) =
                self.ecs_world.resource_mut::<crate::ecs::MobSpawnerState>()
            {
                spawner.drop_counter = spawner.drop_counter.wrapping_add(1);
                spawner.drop_counter
            } else {
                1
            };
            crate::ecs::spawn_drop_entity(&mut self.ecs_world, item, count, pos, counter);
        }

        let player_center = self.session.player.position + Vec3::new(0.0, 0.9, 0.0);
        crate::systems::drops::step_drops_ecs(
            &mut self.ecs_world,
            dt,
            player_center,
            &mut self.session.inventory,
            &self.world,
        );

        if self.debug_overlay_open {
            self.debug_info = self.build_debug_overlay_info(block_hit);
        }

        block_hit.map(|h| h.block_pos)
    }
}
