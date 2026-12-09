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
