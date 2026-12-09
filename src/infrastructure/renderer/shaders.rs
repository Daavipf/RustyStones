pub const VERTEX_SHADER: &str = r#"#version 330 core
layout (location = 0) in vec3 a_pos;
layout (location = 1) in float a_shade;
layout (location = 2) in vec2 a_atlas_uv;
layout (location = 3) in vec2 a_local_uv;
layout (location = 4) in float a_hurt_flash;
layout (location = 5) in float a_sky_light;
layout (location = 6) in vec3 a_tint_color;

uniform mat4 u_mvp;

out float v_shade;
out vec2 v_atlas_uv;
out vec2 v_local_uv;
out float v_dist;
out float v_hurt_flash;
out float v_sky_light;
out vec3 v_tint_color;

void main() {
    vec4 world_pos = vec4(a_pos, 1.0);
    gl_Position = u_mvp * world_pos;
    v_shade = a_shade;
    v_atlas_uv = a_atlas_uv;
    v_local_uv = a_local_uv;
    v_dist = gl_Position.w;
    v_hurt_flash = a_hurt_flash;
    v_sky_light = a_sky_light;
    v_tint_color = a_tint_color;
}
"#;

pub const FRAGMENT_SHADER: &str = r#"#version 330 core
in float v_shade;
in vec2 v_atlas_uv;
in vec2 v_local_uv;
in float v_dist;
in float v_hurt_flash;
in float v_sky_light;
in vec3 v_tint_color;

uniform sampler2D u_atlas;
uniform float u_daylight;
uniform vec3 u_sky_color;
uniform vec3 u_fog_color;

out vec4 frag_color;

void main() {
    vec4 tex_color = texture(u_atlas, v_atlas_uv);
    // Alpha Cutout estilo Minecraft: descarta pixels transparentes em folhas, overlays e skins
    if (tex_color.a < 0.5) {
        discard;
    }

    float sun_contrib = clamp(v_sky_light * u_daylight, 0.0, 1.0);
    float cave_ambient = mix(0.06, 0.16, u_daylight);
    float light_level = max(sun_contrib, cave_ambient * mix(0.45, 1.0, v_sky_light));
    float perceptual_light = pow(clamp(light_level, 0.0, 1.0), 1.15);

    vec3 tinted_albedo = tex_color.rgb * v_tint_color;
    vec3 block_color = tinted_albedo * (v_shade * perceptual_light);
    block_color = mix(block_color, vec3(0.95, 0.12, 0.12), clamp(v_hurt_flash, 0.0, 0.72));

    vec3 horizon_color = mix(u_fog_color, u_sky_color, 0.45);
    float fog_factor = clamp((v_dist - 64.0) / 48.0, 0.0, 1.0);
    frag_color = vec4(mix(block_color, horizon_color, fog_factor), 1.0);
}
"#;

pub const LINE_VERTEX_SHADER: &str = r#"#version 330 core
layout (location = 0) in vec3 a_pos;
uniform mat4 u_mvp;
void main() {
    gl_Position = u_mvp * vec4(a_pos, 1.0);
}
"#;

pub const LINE_FRAGMENT_SHADER: &str = r#"#version 330 core
out vec4 frag_color;
void main() {
    frag_color = vec4(0.1, 0.1, 0.1, 1.0);
}
"#;

pub const HUD_VERTEX_SHADER: &str = r#"#version 330 core
layout (location = 0) in vec2 a_pos;
layout (location = 1) in vec2 a_uv;
layout (location = 2) in vec4 a_color;
layout (location = 3) in float a_tex_mode;

uniform mat4 u_ortho;

out vec2 v_uv;
out vec4 v_color;
out float v_tex_mode;

void main() {
    gl_Position = u_ortho * vec4(a_pos, 0.0, 1.0);
    v_uv = a_uv;
    v_color = a_color;
    v_tex_mode = a_tex_mode;
}
"#;

pub const HUD_FRAGMENT_SHADER: &str = r#"#version 330 core
in vec2 v_uv;
in vec4 v_color;
in float v_tex_mode;

uniform sampler2D u_atlas;
uniform sampler2D u_font;
uniform sampler2D u_ui;

out vec4 frag_color;

void main() {
    if (v_tex_mode > 2.5) {
        vec4 tex = texture(u_ui, v_uv);
        if (tex.a < 0.05) discard;
        frag_color = tex * v_color;
    } else if (v_tex_mode > 1.5) {
        vec4 glyph = texture(u_font, v_uv);
        frag_color = vec4(v_color.rgb, v_color.a * glyph.a);
    } else if (v_tex_mode > 0.5) {
        vec4 tex = texture(u_atlas, v_uv);
        if (tex.a < 0.05) discard;
        frag_color = tex * v_color;
    } else {
        frag_color = v_color;
    }
}
"#;

pub const SKY_VERTEX_SHADER: &str = r#"#version 330 core
layout (location = 0) in vec3 a_pos;

uniform mat4 u_sky_vp;

out vec3 v_dir;

void main() {
    v_dir = a_pos;
    vec4 clip = u_sky_vp * vec4(a_pos, 1.0);
    gl_Position = clip.xyww;
}
"#;

pub const SKY_FRAGMENT_SHADER: &str = r#"#version 330 core
in vec3 v_dir;

uniform vec3 u_sky_color;
uniform vec3 u_fog_color;
uniform vec3 u_sun_dir;
uniform mat3 u_star_rot;
uniform float u_star_visibility;

out vec4 frag_color;

float star_hash(vec3 p) {
    p = fract(p * vec3(443.897, 441.423, 437.195));
    p += dot(p, p.yzx + 19.19);
    return fract((p.x + p.y) * p.z);
}

float sample_minecraft_stars(vec3 dir) {
    vec3 a = abs(dir);
    float face = 0.0;
    vec2 uv = vec2(0.0);
    if (a.x >= a.y && a.x >= a.z) {
        face = dir.x > 0.0 ? 0.0 : 1.0;
        uv = dir.yz / max(a.x, 1e-5);
    } else if (a.y >= a.x && a.y >= a.z) {
        face = dir.y > 0.0 ? 2.0 : 3.0;
        uv = dir.xz / max(a.y, 1e-5);
    } else {
        face = dir.z > 0.0 ? 4.0 : 5.0;
        uv = dir.xy / max(a.z, 1e-5);
    }

    vec2 grid = (uv * 0.5 + 0.5) * 42.0;
    vec2 cell = floor(grid);
    vec2 f = fract(grid);

    float h = star_hash(vec3(cell, face));
    if (h < 0.948) {
        return 0.0;
    }

    vec2 jitter = vec2(fract(h * 19.73), fract(h * 47.19)) * 0.44 - 0.22;
    vec2 d = abs(f - 0.5 - jitter);
    float star_size = mix(0.065, 0.115, fract(h * 91.3));
    float mask = step(max(d.x, d.y), star_size);
    float brightness = mix(0.55, 1.0, fract(h * 137.5));
    return mask * brightness;
}

void main() {
    vec3 dir = normalize(v_dir);
    vec3 sun_dir = normalize(u_sun_dir);
    vec3 horizon_color = mix(u_fog_color, u_sky_color, 0.45);

    // Gradiente vertical padrão do céu (zênite -> horizonte -> hemisfério inferior)
    float up = clamp(dir.y, 0.0, 1.0);
    float horizon_blend = pow(1.0 - up, 2.35);
    vec3 col = mix(u_sky_color, horizon_color, horizon_blend);

    // Abaixo do horizonte escurece suavemente preservando a fusão com a névoa do terreno distante
    if (dir.y < 0.0) {
        float down = smoothstep(0.0, -0.55, dir.y);
        vec3 lower_color = horizon_color * 0.62;
        col = mix(horizon_color, lower_color, down);
    }

    // Gradiente direcional no nascer e pôr do sol
    float twilight_raw = clamp(1.0 - abs(sun_dir.y + 0.02) / 0.30, 0.0, 1.0);
    float twilight = twilight_raw * twilight_raw * (3.0 - 2.0 * twilight_raw);
    if (twilight > 0.001) {
        vec2 dir_xz = dir.xz;
        vec2 sun_xz = sun_dir.xz;
        float sun_xz_len = length(sun_xz);
        float dir_xz_len = length(dir_xz);
        float sun_align = (sun_xz_len > 1e-4 && dir_xz_len > 1e-4)
            ? max(dot(dir_xz / dir_xz_len, sun_xz / sun_xz_len), 0.0)
            : 0.0;

        float band = pow(clamp(1.0 - abs(dir.y) * 1.55, 0.0, 1.0), 2.0);
        float horizon_cut = smoothstep(-0.18, 0.03, dir.y);
        float glow_strength = twilight * band * horizon_cut * (0.28 + 0.72 * pow(sun_align, 2.2));
        vec3 warm_edge = vec3(0.95, 0.38, 0.16);
        vec3 warm_core = vec3(1.00, 0.74, 0.34);
        vec3 sunset_color = mix(warm_edge, warm_core, pow(sun_align, 3.0));
        col = mix(col, sunset_color, clamp(glow_strength * 0.88, 0.0, 0.92));
    }

    // Estrelas noturnas no padrão quadrado do Minecraft, girando com o céu
    if (u_star_visibility > 0.01 && dir.y > -0.02) {
        float above_horizon = smoothstep(-0.02, 0.24, dir.y);
        float star = sample_minecraft_stars(normalize(u_star_rot * dir));
        col += vec3(0.90, 0.94, 1.0) * (star * u_star_visibility * above_horizon);
    }

    frag_color = vec4(col, 1.0);
}
"#;

pub const CELESTIAL_VERTEX_SHADER: &str = r#"#version 330 core
layout (location = 0) in vec3 a_pos;
layout (location = 1) in vec2 a_uv;

uniform mat4 u_sky_vp;

out vec2 v_uv;
out vec3 v_dir;

void main() {
    v_dir = a_pos;
    v_uv = a_uv;
    vec4 clip = u_sky_vp * vec4(a_pos, 1.0);
    gl_Position = clip.xyww;
}
"#;

pub const CELESTIAL_FRAGMENT_SHADER: &str = r#"#version 330 core
in vec2 v_uv;
in vec3 v_dir;

uniform sampler2D u_tex;
uniform float u_alpha;

out vec4 frag_color;

void main() {
    vec4 tex = texture(u_tex, v_uv);
    float horizon_fade = smoothstep(-0.12, 0.04, normalize(v_dir).y);
    float a = tex.a * u_alpha * horizon_fade;
    if (a < 0.01) {
        discard;
    }
    frag_color = vec4(tex.rgb, a);
}
"#;

pub const CLOUD_VERTEX_SHADER: &str = r#"#version 330 core
layout (location = 0) in vec3 a_pos;
layout (location = 1) in float a_shade;

uniform mat4 u_mvp;
uniform vec3 u_offset;

out float v_shade;
out vec3 v_world_pos;

void main() {
    vec3 world_pos = a_pos + u_offset;
    v_world_pos = world_pos;
    v_shade = a_shade;
    gl_Position = u_mvp * vec4(world_pos, 1.0);
}
"#;

pub const CLOUD_FRAGMENT_SHADER: &str = r#"#version 330 core
in float v_shade;
in vec3 v_world_pos;

uniform vec3 u_camera_pos;
uniform vec3 u_cloud_color;
uniform vec3 u_fog_color;
uniform float u_cloud_alpha;

out vec4 frag_color;

void main() {
    float dist = length(v_world_pos.xz - u_camera_pos.xz);
    float dist_fade = 1.0 - smoothstep(115.0, 185.0, dist);
    if (dist_fade < 0.01) {
        discard;
    }

    vec3 col = u_cloud_color * v_shade;
    float fog = clamp((dist - 95.0) / 85.0, 0.0, 1.0);
    col = mix(col, u_fog_color, fog * 0.55);
    frag_color = vec4(col, u_cloud_alpha * dist_fade);
}
"#;
