use glfw::Context;

use crate::ecs::World;
use crate::platform::{InputState, PlatformWindow, Time};

pub fn poll_input_system(world: &mut World) {
    let now = world.resource::<PlatformWindow>().glfw.get_time();
    {
        let time = world.resource_mut::<Time>();
        time.delta = (now - time.last_frame).min(0.1) as f32;
        time.last_frame = now;
        time.fps_timer += time.delta;
        time.frame_count += 1;

        if time.fps_timer >= 0.5 {
            time.fps = time.frame_count as f32 / time.fps_timer;
            time.fps_timer = 0.0;
            time.frame_count = 0;
            let title = format!("Rusty Stones | FPS: {:.0}", time.fps);
            world
                .resource_mut::<PlatformWindow>()
                .window
                .set_title(&title);
        }
    }

    {
        let input = world.resource_mut::<InputState>();
        input.mouse_delta = (0.0, 0.0);
        input.scroll_delta = (0.0, 0.0);
        input.keys_just_pressed.clear();
        input.mouse_buttons_just_pressed.clear();
        input.typed_chars.clear();
    }

    let mut polled = Vec::new();
    {
        let platform = world.resource_mut::<PlatformWindow>();
        platform.glfw.poll_events();
        for (_, event) in glfw::flush_messages(&platform.events) {
            polled.push(event);
        }
    }

    let mut input = std::mem::take(world.resource_mut::<InputState>());
    {
        let platform = world.resource_mut::<PlatformWindow>();
        for event in polled {
            input.process_event(event, &mut platform.window);
        }
    }
    *world.resource_mut::<InputState>() = input;
}

pub fn swap_buffers_system(world: &mut World) {
    world.resource_mut::<PlatformWindow>().window.swap_buffers();
}
