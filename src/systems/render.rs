use crate::ecs::World;
use crate::math::{Mat4, Vec3};
use crate::platform::InputState;
use crate::render::{ChunkMesh, ShaderProgram};

use super::camera::FlyCamera;

const VERT_SHADER: &str = r#"
#version 330 core
layout (location = 0) in vec3 aPos;
layout (location = 1) in vec3 aColor;

out vec3 vColor;
uniform mat4 uViewProj;

void main() {
    vColor = aColor;
    gl_Position = uViewProj * vec4(aPos, 1.0);
}
"#;

const FRAG_SHADER: &str = r#"
#version 330 core
in vec3 vColor;
out vec4 FragColor;

void main() {
    FragColor = vec4(vColor, 1.0);
}
"#;

pub fn init_renderer_system(world: &mut World) {
    let shader = ShaderProgram::new(VERT_SHADER, FRAG_SHADER);
    world.insert_resource(shader);
}

pub fn render_world_system(world: &mut World) {
    let (w, h) = world.resource::<InputState>().framebuffer_size;
    let aspect = w as f32 / h.max(1) as f32;

    let Some(cam_storage) = world.get_storage::<FlyCamera>() else {
        return;
    };
    let Some((_, cam)) = cam_storage.iter().next() else {
        return;
    };

    let proj = Mat4::perspective(cam.fov_deg.to_radians(), aspect, 0.1, 512.0);
    let view = Mat4::look_at(
        cam.position,
        cam.position.add(cam.forward()),
        Vec3::new(0.0, 1.0, 0.0),
    );
    let view_proj = proj.mul(view);

    unsafe {
        gl::ClearColor(0.53, 0.81, 0.92, 1.0);
        gl::Clear(gl::COLOR_BUFFER_BIT | gl::DEPTH_BUFFER_BIT);
    }

    let shader = world.resource::<ShaderProgram>();
    shader.bind();
    shader.set_mat4("uViewProj", &view_proj.0);

    if let Some(meshes) = world.get_storage::<ChunkMesh>() {
        for (_, mesh) in meshes.iter() {
            mesh.draw();
        }
    }
}
