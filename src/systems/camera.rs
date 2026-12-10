use glfw::Key;

use crate::ecs::World;
use crate::math::Vec3;
use crate::platform::{InputState, Time};

pub struct FlyCamera {
    pub position: Vec3,
    pub yaw: f32,
    pub pitch: f32,
    pub speed: f32,
    pub sensitivity: f32,
    pub fov_deg: f32,
}

impl FlyCamera {
    pub fn forward(&self) -> Vec3 {
        let (sy, cy) = self.yaw.to_radians().sin_cos();
        let (sp, cp) = self.pitch.to_radians().sin_cos();
        Vec3::new(cy * cp, sp, sy * cp).normalize()
    }
}

pub fn spawn_camera_system(world: &mut World) {
    let cam_entity = world.spawn();
    world.insert_component(
        cam_entity,
        FlyCamera {
            position: Vec3::new(8.0, 32.0, 32.0),
            yaw: -90.0,
            pitch: -20.0,
            speed: 18.0,
            sensitivity: 0.12,
            fov_deg: 70.0,
        },
    );
}

pub fn update_camera_system(world: &mut World) {
    let dt = world.resource::<Time>().delta;
    let (dx, dy) = world.resource::<InputState>().mouse_delta;
    let forward_in = world.resource::<InputState>().is_key_down(Key::W);
    let back_in = world.resource::<InputState>().is_key_down(Key::S);
    let left_in = world.resource::<InputState>().is_key_down(Key::A);
    let right_in = world.resource::<InputState>().is_key_down(Key::D);
    let up_in = world.resource::<InputState>().is_key_down(Key::Space);
    let down_in = world.resource::<InputState>().is_key_down(Key::LeftShift);
    let sprint_in = world.resource::<InputState>().is_key_down(Key::LeftControl);

    let Some(storage) = world.get_storage_mut::<FlyCamera>() else {
        return;
    };

    for (_, cam) in storage.iter_mut() {
        cam.yaw += dx * cam.sensitivity;
        cam.pitch = (cam.pitch - dy * cam.sensitivity).clamp(-89.0, 89.0);

        let forward = cam.forward();
        let world_up = Vec3::new(0.0, 1.0, 0.0);
        let right = forward.cross(world_up).normalize();

        let mut wish = Vec3::default();
        if forward_in {
            wish = wish.add(forward);
        }
        if back_in {
            wish = wish.sub(forward);
        }
        if right_in {
            wish = wish.add(right);
        }
        if left_in {
            wish = wish.sub(right);
        }
        if up_in {
            wish = wish.add(world_up);
        }
        if down_in {
            wish = wish.sub(world_up);
        }

        let mult = if sprint_in { 2.5 } else { 1.0 };
        let velocity = wish.normalize().scale(cam.speed * mult * dt);
        cam.position = cam.position.add(velocity);
    }
}
