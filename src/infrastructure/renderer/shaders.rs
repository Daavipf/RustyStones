pub const VERTEX_SHADER: &str = r#"#version 330 core
layout (location = 0) in vec3 a_pos;
layout (location = 1) in float a_shade;
layout (location = 2) in vec2 a_atlas_uv;
layout (location = 3) in vec2 a_local_uv;
layout (location = 4) in float a_hurt_flash;

uniform mat4 u_mvp;

out float v_shade;
out vec2 v_atlas_uv;
out vec2 v_local_uv;
out float v_dist;
out float v_hurt_flash;

void main() {
    vec4 world_pos = vec4(a_pos, 1.0);
    gl_Position = u_mvp * world_pos;
    v_shade = a_shade;
    v_atlas_uv = a_atlas_uv;
    v_local_uv = a_local_uv;
    v_dist = gl_Position.w;
    v_hurt_flash = a_hurt_flash;
}
"#;

pub const FRAGMENT_SHADER: &str = r#"#version 330 core
in float v_shade;
in vec2 v_atlas_uv;
in vec2 v_local_uv;
in float v_dist;
in float v_hurt_flash;

uniform sampler2D u_atlas;

out vec4 frag_color;

void main() {
    vec3 tex_color = texture(u_atlas, v_atlas_uv).rgb * v_shade;

    vec2 edge_dist = min(v_local_uv, 1.0 - v_local_uv);
    float d = min(edge_dist.x, edge_dist.y);
    vec2 fw = fwidth(v_local_uv);
    float pixel_size = max(fw.x, fw.y);
    float border_width = max(0.015, pixel_size * 1.0);
    float dist_fade = 1.0 - clamp((v_dist - 16.0) / 40.0, 0.0, 1.0);
    float border_mask = (1.0 - smoothstep(border_width * 0.5, border_width * 1.5, d)) * dist_fade;

    vec3 block_color = mix(tex_color, tex_color * 0.88, border_mask);
    block_color = mix(block_color, vec3(0.95, 0.12, 0.12), clamp(v_hurt_flash, 0.0, 0.72));

    vec3 sky_color = vec3(0.53, 0.81, 0.92);
    float fog_factor = clamp((v_dist - 64.0) / 48.0, 0.0, 1.0);
    frag_color = vec4(mix(block_color, sky_color, fog_factor), 1.0);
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
        frag_color = texture(u_ui, v_uv) * v_color;
    } else if (v_tex_mode > 1.5) {
        vec4 glyph = texture(u_font, v_uv);
        frag_color = vec4(v_color.rgb, v_color.a * glyph.a);
    } else if (v_tex_mode > 0.5) {
        frag_color = texture(u_atlas, v_uv) * v_color;
    } else {
        frag_color = v_color;
    }
}
"#;
