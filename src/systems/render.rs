use crate::components::{
    CameraPerspective, Collider, DropItem, Health, Hunger, Mob, PlayerCamera, RiggedPose, Transform,
};
use crate::ecs::World;
use crate::items::PlayerInventory;
use crate::math::{Mat4, Vec3};
use crate::platform::{InputState, Time};
use crate::render::{
    part_model_matrix, BitmapTextRenderer, ChunkMesh, OverlayRenderer, PlayerMesh, RiggedModel,
    RiggedModels, ShaderProgram, SkyRenderer, TextureAtlas, UiRenderer, WorldTime,
};
use crate::systems::debug::DebugHudState;
use crate::systems::game_state::{GameMode, GameState};
use crate::systems::interaction::BlockInteraction;
use crate::voxel::{VoxelWorld, CHUNK_SIZE};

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
uniform float uDamageFlash;

void main() {
    vec4 texel = texture(uAtlas, vUv);
    if (texel.a < 0.1) {
        discard;
    }

    float effectiveLight = max(vLight * uDaylight, 0.11);
    vec3 litColor = texel.rgb * vTint * effectiveLight;
    litColor = mix(litColor, vec3(0.95, 0.15, 0.15), clamp(uDamageFlash, 0.0, 0.65));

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
    let rigged_models = RiggedModels::new();
    let sky_renderer = SkyRenderer::new();
    let text_renderer = BitmapTextRenderer::new();

    unsafe {
        gl::Enable(gl::BLEND);
        gl::BlendFunc(gl::SRC_ALPHA, gl::ONE_MINUS_SRC_ALPHA);
    }

    world.insert_resource(shader);
    world.insert_resource(atlas);
    world.insert_resource(rigged_models);
    world.insert_resource(sky_renderer);
    world.insert_resource(text_renderer);
}

pub fn render_world_system(world: &mut World) {
    let dt = world.resource::<Time>().delta;
    let fps = world.resource::<Time>().fps;
    let game_mode = world.resource::<GameState>().mode;
    if game_mode == GameMode::Playing || game_mode == GameMode::MainMenu {
        world.resource_mut::<WorldTime>().advance(dt);
    }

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

    // 1. Céu atmosférico dinâmico
    {
        let wt = world.resource::<WorldTime>();
        let sky_renderer = world.resource::<SkyRenderer>();
        sky_renderer.draw(&view_proj, cam.computed_eye, wt);
    }

    // 2. Terreno voxel texturizado
    let atlas = world.resource::<TextureAtlas>();
    atlas.bind(0);

    let shader = world.resource::<ShaderProgram>();
    shader.bind();
    shader.set_int("uAtlas", 0);
    shader.set_mat4("uViewProj", &view_proj.0);
    shader.set_mat4("uModel", &IDENTITY_MAT4);
    shader.set_float("uDaylight", skylight);
    shader.set_float("uDamageFlash", 0.0);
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

    // 3. Modelo 3D articulado do jogador (3ª pessoa) e dos mobs com atlas de skins 64x64
    let rigged_models = world.resource::<RiggedModels>();
    rigged_models.skin_atlas.bind(0);

    let player_transform = world
        .get_storage::<Transform>()
        .and_then(|s| s.get(player_entity))
        .copied();
    let player_health = world
        .get_storage::<Health>()
        .and_then(|s| s.get(player_entity))
        .copied();
    let player_hunger = world
        .get_storage::<Hunger>()
        .and_then(|s| s.get(player_entity))
        .copied();

    if game_mode != GameMode::MainMenu && cam.perspective != CameraPerspective::FirstPerson {
        if let (Some(t), Some(col), Some(pose)) = (
            player_transform,
            world
                .get_storage::<Collider>()
                .and_then(|s| s.get(player_entity))
                .copied(),
            world
                .get_storage::<RiggedPose>()
                .and_then(|s| s.get(player_entity))
                .copied(),
        ) {
            let scale_y = (col.half_extents.y * 2.0) / col.standing_height;
            let flash = player_health.map_or(0.0, |hp| hp.hurt_flash);
            shader.set_float("uDamageFlash", flash);
            draw_rigged_entity(shader, &rigged_models.player, t, scale_y, pose, true);
        }
    }

    if let (Some(mobs), Some(transforms), Some(poses)) = (
        world.get_storage::<Mob>(),
        world.get_storage::<Transform>(),
        world.get_storage::<RiggedPose>(),
    ) {
        let healths = world.get_storage::<Health>();
        for (me, mob) in mobs.iter() {
            let (Some(t), Some(pose)) = (transforms.get(me), poses.get(me)) else {
                continue;
            };
            let flash = healths
                .and_then(|hs| hs.get(me))
                .map_or(0.0, |hp| hp.hurt_flash);
            shader.set_float("uDamageFlash", flash);
            let model = rigged_models.get(mob.kind.skin());
            draw_rigged_entity(shader, model, *t, 1.0, *pose, false);
        }
    }

    // 3.5 Entidades DropItem flutuando e girando no mundo
    atlas.bind(0);
    shader.set_float("uDamageFlash", 0.0);
    if let (Some(drops), Some(transforms), Some(player_meshes)) = (
        world.get_storage::<DropItem>(),
        world.get_storage::<Transform>(),
        world.get_storage::<PlayerMesh>(),
    ) {
        if let Some(unit_cube) = player_meshes.get(player_entity) {
            for (de, drop) in drops.iter() {
                if let Some(dt_comp) = transforms.get(de) {
                    let bob = (drop.age * 3.2 + drop.bob_phase).sin() * 0.06;
                    let rad = dt_comp.yaw.to_radians();
                    let (s, c) = rad.sin_cos();
                    let scale = 0.28;
                    let model = [
                        c * scale,
                        0.0,
                        -s * scale,
                        0.0,
                        0.0,
                        scale * 0.32,
                        0.0,
                        0.0,
                        s * scale,
                        0.0,
                        c * scale,
                        0.0,
                        dt_comp.position.x,
                        dt_comp.position.y + bob,
                        dt_comp.position.z,
                        1.0,
                    ];
                    shader.set_mat4("uModel", &model);
                    unit_cube.mesh.draw();
                }
            }
        }
    }

    // 4. Seleção de bloco, rachaduras de quebra e mira

    let interaction = world.resource::<BlockInteraction>();

    let inv_opt = world
        .get_storage::<PlayerInventory>()
        .and_then(|s| s.get(player_entity))
        .cloned();

    if game_mode == GameMode::Playing {
        let overlay = world.resource::<OverlayRenderer>();
        if let Some(hit) = interaction.target {
            overlay.draw_block_selection(&view_proj.0, hit.block_pos, interaction.break_progress);
        }

        let ui_open = inv_opt.as_ref().is_some_and(|inv| inv.mode.is_open());
        if !ui_open {
            overlay.draw_crosshair(aspect);
        }
    }

    // 5. Painel de depuração F3
    if game_mode == GameMode::Playing && world.resource::<DebugHudState>().visible {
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

        let held_name = inv_opt
            .as_ref()
            .and_then(|inv| inv.held_stack())
            .map_or("Empty", |st| st.item.def().name);

        let mob_count = world.get_storage::<Mob>().map_or(0, |s| s.iter().count());
        let hp_val = player_health.map_or(20.0, |h| h.current);
        let food_val = player_hunger.map_or(20.0, |h| h.food);
        let world_seed = world.resource::<VoxelWorld>().seed;

        let lines = [
            format!(
                "Rusty Stones (Seed: {}) | FPS: {:.0} | Mobs: {} | HP: {:.0}/20 | Food: {:.0}/20",
                world_seed, fps, mob_count, hp_val, food_val
            ),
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
                "Hand: {} [1-9] | [E] Inventory | [F5] Camera | [F3] HUD",
                held_name
            ),
        ];

        world
            .resource::<BitmapTextRenderer>()
            .draw_lines(w as f32, h as f32, 12.0, 12.0, 2.0, &lines);
    }

    // 6. Hotbar, barras de Vida/Fome, inventário 2x2 e Crafting Table 3x3
    if game_mode == GameMode::Playing {
        if let Some(inv) = inv_opt {
            let cursor_pos = world.resource::<InputState>().cursor_pos;
            let text_renderer = world.resource::<BitmapTextRenderer>();
            world.resource::<UiRenderer>().draw_inventory_ui(
                text_renderer,
                w as f32,
                h as f32,
                cursor_pos,
                &inv,
                player_health,
                player_hunger,
            );
        }
    } else {
        let cursor_pos = world.resource::<InputState>().cursor_pos;
        let text_renderer = world.resource::<BitmapTextRenderer>();
        let seed_str = &world.resource::<GameState>().seed_input;
        world.resource::<UiRenderer>().draw_state_overlay(
            text_renderer,
            w as f32,
            h as f32,
            cursor_pos,
            game_mode,
            seed_str,
        );
    }
}

fn draw_rigged_entity(
    shader: &ShaderProgram,
    model: &RiggedModel,
    t: Transform,
    scale_y: f32,
    pose: RiggedPose,
    use_pitch_on_head: bool,
) {
    let head_pitch = if use_pitch_on_head {
        -t.pitch.clamp(-45.0, 45.0).to_radians()
    } else {
        0.0
    };

    let parts = [
        (&model.head, head_pitch, 0.0),
        (&model.body, 0.0, 0.0),
        (&model.arm_left, pose.arm_left_x, 0.0),
        (&model.arm_right, pose.arm_right_x, 0.0),
        (&model.leg_left, pose.leg_left_x, 0.0),
        (&model.leg_right, pose.leg_right_x, 0.0),
    ];

    for (part, rx, ry) in parts {
        let mat = part_model_matrix(t.position, t.yaw, scale_y, part.pivot, rx, ry);
        shader.set_mat4("uModel", &mat);
        part.mesh.draw();
    }
}
