use crate::components::{CameraPerspective, Collider, PlayerCamera, Transform};
use crate::ecs::World;
use crate::math::{Mat4, Vec3};
use crate::platform::{InputState, Time};
use crate::render::{
    BitmapTextRenderer, ChunkMesh, OverlayRenderer, PlayerMesh, ShaderProgram, SkyRenderer,
    TextureAtlas, WorldTime,
};
use crate::systems::debug::DebugHudState;
use crate::systems::interaction::BlockInteraction;
use crate::voxel::CHUNK_SIZE;

const VERT_SHADER: &str = r#"
#version 330 core
layout (location = 0) in vec3 aPos;
layout (location = 1) in vec2 aUv;
layout (location = 2) in vec3 aTint;
layout (location = 3) in float aLight;

out vec2 vUv;
out vec3 vTint;
out float vLight;
out vec3 vWorldPos;

uniform mat4 uViewProj;
uniform mat4 uModel;

void main() {
    vec4 worldPos = uModel * vec4(aPos, 1.0);
    vWorldPos = worldPos.xyz;
    vUv = aUv;
    vTint = aTint;
    vLight = aLight;
    gl_Position = uViewProj * worldPos;
}
"#;

const FRAG_SHADER: &str = r#"
#version 330 core
in vec2 vUv;
in vec3 vTint;
in float vLight;
in vec3 vWorldPos;

out vec4 FragColor;

uniform sampler2D uAtlas;
uniform float uDaylight;
uniform vec3 uFogColor;
uniform vec3 uCamPos;

void main() {
    vec4 texel = texture(uAtlas, vUv);
    if (texel.a < 0.1) {
        discard;
    }

    // Iluminação combinada: skylight modulada pela intensidade solar do WorldTime
    float effectiveLight = max(vLight * uDaylight, 0.11);
    vec3 litColor = texel.rgb * vTint * effectiveLight;

    // Neblina atmosférica sincronizada com WorldTime::fog_color
    float dist = length(vWorldPos - uCamPos);
    float fogFactor = clamp((dist - 48.0) / 48.0, 0.0, 1.0);
    vec3 finalColor = mix(litColor, uFogColor, fogFactor * fogFactor);

    FragColor = vec4(finalColor, texel.a);
}
"#;

const IDENTITY_MAT4: [f32; 16] = [
    1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 1.0,
];

pub fn init_renderer_system(world: &mut World) {
    let shader = ShaderProgram::new(VERT_SHADER, FRAG_SHADER);
    let atlas = TextureAtlas::new();
    let sky_renderer = SkyRenderer::new();
    let text_renderer = BitmapTextRenderer::new();

    unsafe {
        gl::Enable(gl::BLEND);
        gl::BlendFunc(gl::SRC_ALPHA, gl::ONE_MINUS_SRC_ALPHA);
    }

    world.insert_resource(shader);
    world.insert_resource(atlas);
    world.insert_resource(sky_renderer);
    world.insert_resource(text_renderer);
}

pub fn render_world_system(world: &mut World) {
    let dt = world.resource::<Time>().delta;
    let fps = world.resource::<Time>().fps;
    world.resource_mut::<WorldTime>().advance(dt);

    let (w, h) = world.resource::<InputState>().framebuffer_size;
    let aspect = w as f32 / h.max(1) as f32;

    let Some(cam_storage) = world.get_storage::<PlayerCamera>() else {
        return;
    };
    let Some((player_entity, cam)) = cam_storage.iter().next() else {
        return;
    };
    let cam = *cam;

    let proj = Mat4::perspective(cam.fov_deg.to_radians(), aspect, 0.1, 512.0);
    let view = Mat4::look_at(
        cam.computed_eye,
        cam.computed_target,
        Vec3::new(0.0, 1.0, 0.0),
    );
    let view_proj = proj.mul(view);

    let (skylight, fog_color) = {
        let wt = world.resource::<WorldTime>();
        (wt.skylight_intensity, wt.fog_color)
    };

    unsafe {
        gl::ClearColor(fog_color[0], fog_color[1], fog_color[2], 1.0);
        gl::Clear(gl::COLOR_BUFFER_BIT | gl::DEPTH_BUFFER_BIT);
    }

    // 1. Céu atmosférico dinâmico, sol/lua e nuvens dirigidos por WorldTime
    {
        let wt = world.resource::<WorldTime>();
        let sky_renderer = world.resource::<SkyRenderer>();
        sky_renderer.draw(&view_proj, cam.computed_eye, wt);
    }

    // 2. Terreno voxel texturizado com atlas + mipmaps + tintura + AO/skylight
    let atlas = world.resource::<TextureAtlas>();
    atlas.bind(0);

    let shader = world.resource::<ShaderProgram>();
    shader.bind();
    shader.set_int("uAtlas", 0);
    shader.set_mat4("uViewProj", &view_proj.0);
    shader.set_mat4("uModel", &IDENTITY_MAT4);
    shader.set_float("uDaylight", skylight);
    shader.set_vec3("uFogColor", fog_color);
    shader.set_vec3(
        "uCamPos",
        [cam.computed_eye.x, cam.computed_eye.y, cam.computed_eye.z],
    );

    if let Some(meshes) = world.get_storage::<ChunkMesh>() {
        for (_, mesh) in meshes.iter() {
            mesh.draw();
        }
    }

    // 3. Malha do jogador em terceira pessoa
    let player_transform = world
        .get_storage::<Transform>()
        .and_then(|s| s.get(player_entity))
        .copied();

    if cam.perspective != CameraPerspective::FirstPerson {
        if let (Some(t), Some(colliders), Some(player_meshes)) = (
            player_transform,
            world.get_storage::<Collider>(),
            world.get_storage::<PlayerMesh>(),
        ) {
            if let (Some(col), Some(pm)) = (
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

    // 4. Seleção de bloco, rachaduras de quebra e mira
    let overlay = world.resource::<OverlayRenderer>();
    let interaction = world.resource::<BlockInteraction>();
    if let Some(hit) = interaction.target {
        overlay.draw_block_selection(&view_proj.0, hit.block_pos, interaction.break_progress);
    }
    overlay.draw_crosshair(aspect);

    // 5. Painel de depuração F3 com renderizador bitmap
    if world.resource::<DebugHudState>().visible {
        let pos = player_transform.map_or(cam.computed_eye, |t| t.position);
        let bx = pos.x.floor() as i32;
        let by = pos.y.floor() as i32;
        let bz = pos.z.floor() as i32;
        let cx = bx.div_euclid(CHUNK_SIZE as i32);
        let cz = bz.div_euclid(CHUNK_SIZE as i32);
        let lx = bx.rem_euclid(CHUNK_SIZE as i32);
        let lz = bz.rem_euclid(CHUNK_SIZE as i32);

        let wt = world.resource::<WorldTime>();
        let (hh, mm) = wt.clock_hm();
        let sun_deg = wt.sun_angle_rad.to_degrees();

        let target_line = match interaction.target {
            Some(hit) => format!(
                "Target: {} ({}, {}, {})",
                hit.block.def().name,
                hit.block_pos[0],
                hit.block_pos[1],
                hit.block_pos[2]
            ),
            None => "Target: None".to_string(),
        };

        let lines = [
            format!("Rusty Stones | FPS: {:.0}", fps),
            format!("XYZ: {:.2} / {:.2} / {:.2}", pos.x, pos.y, pos.z),
            format!("Chunk: ({}, {}) [local: {} {} {}]", cx, cz, lx, by, lz),
            target_line,
            format!(
                "Clock: Day {} {:02}:{:02} ({}) | Sun: {:.0} deg | Sky: {:.0}%",
                wt.day_count,
                hh,
                mm,
                wt.period_label(),
                sun_deg,
                wt.skylight_intensity * 100.0
            ),
            format!(
                "Hand: {} [1-4] | [F3] HUD | [F6/F7] Time",
                interaction.selected_block.def().name
            ),
        ];

        world
            .resource::<BitmapTextRenderer>()
            .draw_lines(w as f32, h as f32, 12.0, 12.0, 2.0, &lines);
    }
}
