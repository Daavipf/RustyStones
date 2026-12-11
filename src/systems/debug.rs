use glfw::Key;

use crate::ecs::World;
use crate::platform::{InputState, Time};
use crate::render::WorldTime;
use crate::systems::game_state::GameState;

pub struct DebugHudState {
    pub visible: bool,
}

impl Default for DebugHudState {
    fn default() -> Self {
        Self { visible: true }
    }
}

pub fn debug_hud_toggle_system(world: &mut World) {
    let dt = world.resource::<Time>().delta;
    let (toggle_f3, step_back, step_forward) = {
        let input = world.resource::<InputState>();
        (
            input.is_key_just_pressed(Key::F3),
            input.is_key_down(Key::F6),
            input.is_key_down(Key::F7),
        )
    };

    if toggle_f3 {
        let hud = world.resource_mut::<DebugHudState>();
        hud.visible = !hud.visible;
    }

    // Atalhos F6 / F7 para avançar ou retroceder o ciclo solar em tempo real
    if world.resource::<GameState>().is_playing() && (step_back || step_forward) {
        let dir = if step_forward { 1.0 } else { -1.0 };
        world
            .resource_mut::<WorldTime>()
            .add_time_offset(dir * 0.18 * dt);
    }
}
