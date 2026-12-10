use crate::components::{CameraPerspective, Collider, PlayerCamera, Transform};
use crate::ecs::World;
use crate::math::{Mat4, Vec3};
use crate::platform::InputState;
use crate::render::{ChunkMesh, OverlayRenderer, PlayerMesh, ShaderProgram};
use crate::systems::interaction::BlockInteraction;

const VERT_SHADER: &str = r#"
#version 330 core
layout (location = 0) in vec3 aPos;
layout (location = 1) in vec3 aColor;

out vec3 vColor;
uniform mat4 uViewProj;
uniform mat4 uModel;

void main() {
    vColor = aColor;
    gl_Position = uViewProj * uModel * vec4(aPos, 1.0);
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

const IDENTITY_MAT4: [f32; 16] = [
    1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 1.0,
];

pub fn init_renderer_system(world: &mut World) {
    let shader = ShaderProgram::new(VERT_SHADER, FRAG_SHADER);
    world.insert_resource(shader);
}

pub fn render_world_system(world: &mut World) {
    let (w, h) = world.resource::<InputState>().framebuffer_size;
    let aspect = w as f32 / h.max(1) as f32;

    let Some(cam_storage) = world.get_storage::<PlayerCamera>() else {
        return;
    };
    let Some((player_entity, cam)) = cam_storage.iter().next() else {
        return;
    };

    let proj = Mat4::perspective(cam.fov_deg.to_radians(), aspect, 0.1, 512.0);
    let view = Mat4::look_at(
        cam.computed_eye,
        cam.computed_target,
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
    shader.set_mat4("uModel", &IDENTITY_MAT4);

    if let Some(meshes) = world.get_storage::<ChunkMesh>() {
        for (_, mesh) in meshes.iter() {
            mesh.draw();
        }
    }

    if cam.perspective != CameraPerspective::FirstPerson {
        if let (Some(transforms), Some(colliders), Some(player_meshes)) = (
            world.get_storage::<Transform>(),
            world.get_storage::<Collider>(),
            world.get_storage::<PlayerMesh>(),
        ) {
            if let (Some(t), Some(col), Some(pm)) = (
                transforms.get(player_entity),
                colliders.get(player_entity),
                player_meshes.get(player_entity),
            ) {
                let scale_y = (col.half_extents.y * 2.0) / col.standing_height;
                let model = pm.draw_at(t.position, t.yaw, scale_y);
                shader.set_mat4("uModel", &model);
                pm.mesh.draw();
            }
        }
    }

    let overlay = world.resource::<OverlayRenderer>();
    let interaction = world.resource::<BlockInteraction>();
    if let Some(hit) = interaction.target {
        overlay.draw_block_selection(&view_proj.0, hit.block_pos, interaction.break_progress);
    }
    overlay.draw_crosshair(aspect);
}
