use std::f32::consts::TAU;

use crate::math::{Mat4, Vec3};
use crate::render::ShaderProgram;

const SKY_VERT: &str = r#"
#version 330 core
out vec2 vNdc;

void main() {
    vec2 pos[3] = vec2[3](
        vec2(-1.0, -1.0),
        vec2( 3.0, -1.0),
        vec2(-1.0,  3.0)
    );
    vNdc = pos[gl_VertexID];
    gl_Position = vec4(vNdc, 0.9999, 1.0);
}
"#;

const SKY_FRAG: &str = r#"
#version 330 core
in vec2 vNdc;
out vec4 FragColor;

uniform mat4 uInvViewProj;
uniform vec3 uCamPos;
uniform vec3 uSunDir;
uniform vec3 uFogColor;
uniform float uSkylight;
uniform float uTime;

float hash21(vec2 p) {
    p = fract(p * vec2(123.34, 456.21));
    p += dot(p, p + 45.32);
    return fract(p.x * p.y);
}

float valueNoise(vec2 p) {
    vec2 i = floor(p);
    vec2 f = fract(p);
    f = f * f * (3.0 - 2.0 * f);
    float a = hash21(i);
    float b = hash21(i + vec2(1.0, 0.0));
    float c = hash21(i + vec2(0.0, 1.0));
    float d = hash21(i + vec2(1.0, 1.0));
    return mix(mix(a, b, f.x), mix(c, d, f.x), f.y);
}

float fbmClouds(vec2 p) {
    float v = 0.0;
    float amp = 0.5;
    for (int i = 0; i < 4; i++) {
        v += amp * valueNoise(p);
        p = p * 2.03 + vec2(17.1, 31.7);
        amp *= 0.5;
    }
    return v;
}

void main() {
    vec4 nearPoint = uInvViewProj * vec4(vNdc, -1.0, 1.0);
    vec4 farPoint  = uInvViewProj * vec4(vNdc,  1.0, 1.0);
    vec3 rayDir = normalize((farPoint.xyz / farPoint.w) - (nearPoint.xyz / nearPoint.w));

    float sunHeight = uSunDir.y;
    float dayFactor = smoothstep(-0.22, 0.28, sunHeight);
    float twilightFactor = exp(-pow((sunHeight - 0.01) * 5.2, 2.0));

    vec3 dayZenith   = vec3(0.18, 0.46, 0.88);
    vec3 nightZenith = vec3(0.012, 0.020, 0.055);
    vec3 zenith      = mix(nightZenith, dayZenith, dayFactor);
    vec3 horizon     = uFogColor;

    float upFactor = clamp(rayDir.y, 0.0, 1.0);
    vec3 skyColor = mix(horizon, zenith, pow(upFactor, 0.55));

    // Dispersão Mie frontal ao redor do sol (amanhecer/entardecer/dia)
    float sunDot = max(dot(rayDir, uSunDir), 0.0);
    vec3 scatterTint = mix(vec3(1.0, 0.42, 0.14), vec3(1.0, 0.92, 0.72), dayFactor);
    skyColor += scatterTint * pow(sunDot, 10.0) * (0.30 + twilightFactor * 0.35);

    // Disco solar
    float sunDisk = smoothstep(0.9985, 0.9993, dot(rayDir, uSunDir));
    skyColor += vec3(1.65, 1.45, 1.15) * sunDisk * smoothstep(-0.12, 0.05, sunHeight);

    // Disco lunar oposto ao sol
    vec3 moonDir = -uSunDir;
    float moonDisk = smoothstep(0.9988, 0.9994, dot(rayDir, moonDir));
    skyColor += vec3(0.75, 0.85, 1.05) * moonDisk * (1.0 - dayFactor * 0.75);

    // Estrelas noturnas
    if (dayFactor < 0.45 && rayDir.y > 0.05) {
        vec2 starGrid = floor((rayDir.xz / (rayDir.y + 0.35)) * 140.0);
        float starVal = hash21(starGrid);
        if (starVal > 0.994) {
            float twinkle = 0.65 + 0.35 * sin(uTime * 3.0 + starVal * 100.0);
            skyColor += vec3(0.85, 0.90, 1.0) * twinkle * (1.0 - dayFactor * 2.2);
        }
    }

    // Nuvens em y = 96.0
    if (rayDir.y > 0.03) {
        float cloudPlaneY = 96.0;
        float t = (cloudPlaneY - uCamPos.y) / rayDir.y;
        if (t > 0.0 && t < 1800.0) {
            vec2 cloudUv = (uCamPos.xz + rayDir.xz * t) * 0.008 + vec2(uTime * 0.012, uTime * 0.004);
            float density = fbmClouds(cloudUv);
            float detail  = fbmClouds(cloudUv * 2.4 - vec2(uTime * 0.006, 0.0));
            float coverage = smoothstep(0.50, 0.76, density * 0.8 + detail * 0.25);

            float lightSample = fbmClouds(cloudUv + uSunDir.xz * 0.035);
            float selfShadow = clamp(0.72 + (density - lightSample) * 1.4, 0.45, 1.1);

            vec3 cloudLit = mix(vec3(0.13, 0.16, 0.24), vec3(0.98, 0.97, 0.95), uSkylight);
            cloudLit = mix(cloudLit, vec3(1.0, 0.58, 0.34), twilightFactor * 0.60);
            cloudLit *= selfShadow;

            float distFade = exp(-t * 0.0012);
            skyColor = mix(skyColor, cloudLit, coverage * 0.82 * distFade);
        }
    }

    // Abaixo do horizonte mistura suavemente com a neblina
    if (rayDir.y < 0.0) {
        skyColor = mix(horizon, horizon * 0.68, clamp(-rayDir.y * 3.0, 0.0, 1.0));
    }

    FragColor = vec4(skyColor, 1.0);
}
"#;

/// Resource global responsável pelo ciclo dia/amanhecer/entardecer/noite.
/// `time_of_day`: 0.00 = 06:00 (amanhecer), 0.25 = 12:00 (meio-dia),
///                0.50 = 18:00 (entardecer), 0.75 = 00:00 (meia-noite).
pub struct WorldTime {
    pub time_of_day: f32,
    pub day_speed: f32,
    pub day_count: u32,
    pub elapsed: f32,
    pub sun_angle_rad: f32,
    pub sun_direction: Vec3,
    pub skylight_intensity: f32,
    pub fog_color: [f32; 3],
}

impl Default for WorldTime {
    fn default() -> Self {
        let mut wt = Self {
            time_of_day: 0.04,      // Amanhecer inicial para evidenciar a transição contínua
            day_speed: 1.0 / 180.0, // Ciclo completo de 24h em 3 minutos reais
            day_count: 1,
            elapsed: 0.0,
            sun_angle_rad: 0.0,
            sun_direction: Vec3::new(0.0, 1.0, 0.0),
            skylight_intensity: 1.0,
            fog_color: [0.62, 0.82, 0.96],
        };
        wt.recompute_atmosphere();
        wt
    }
}

impl WorldTime {
    pub fn advance(&mut self, dt: f32) {
        self.elapsed += dt;
        let next = self.time_of_day + self.day_speed * dt;
        if next >= 1.0 {
            self.day_count += next.floor() as u32;
        }
        self.time_of_day = next.rem_euclid(1.0);
        self.recompute_atmosphere();
    }

    pub fn add_time_offset(&mut self, delta_fraction: f32) {
        let next = self.time_of_day + delta_fraction;
        if next >= 1.0 {
            self.day_count += next.floor() as u32;
        }
        self.time_of_day = next.rem_euclid(1.0);
        self.recompute_atmosphere();
    }

    pub fn recompute_atmosphere(&mut self) {
        // 0.0 -> 0 rad (nascer do sol no horizonte Leste), 0.25 -> PI/2 (zênite),
        // 0.50 -> PI (poente no horizonte Oeste), 0.75 -> 3*PI/2 (nadir)
        self.sun_angle_rad = self.time_of_day * TAU;
        let (sin_a, cos_a) = self.sun_angle_rad.sin_cos();

        self.sun_direction = Vec3::new(cos_a * 0.92, sin_a, 0.32).normalize();
        let sun_y = self.sun_direction.y;

        // Curva suave de intensidade luminosa do céu (0.14 à noite até 1.00 ao meio-dia)
        let raw_day = ((sun_y + 0.24) / 0.52).clamp(0.0, 1.0);
        let smooth_day = raw_day * raw_day * (3.0 - 2.0 * raw_day);
        self.skylight_intensity = 0.14 + smooth_day * 0.86;

        // Cor da neblina/horizonte combinando dia, noite e pico dourado/alaranjado no horizonte
        let twilight = (-((sun_y - 0.01) * 5.2).powi(2)).exp() * 0.72;
        let base_r = 0.035 * (1.0 - smooth_day) + 0.62 * smooth_day;
        let base_g = 0.055 * (1.0 - smooth_day) + 0.82 * smooth_day;
        let base_b = 0.115 * (1.0 - smooth_day) + 0.96 * smooth_day;

        self.fog_color = [
            base_r * (1.0 - twilight) + 0.96 * twilight,
            base_g * (1.0 - twilight) + 0.44 * twilight,
            base_b * (1.0 - twilight) + 0.18 * twilight,
        ];
    }

    /// Retorna `(hora, minuto)` no formato 24h (0.00 = 06:00, 0.25 = 12:00, 0.75 = 00:00).
    pub fn clock_hm(&self) -> (u32, u32) {
        let shifted = (self.time_of_day + 0.25).fract();
        let total_minutes = (shifted * 1440.0).floor() as u32;
        ((total_minutes / 60) % 24, total_minutes % 60)
    }

    pub fn period_label(&self) -> &'static str {
        let sun_y = self.sun_direction.y;
        if sun_y > 0.22 {
            "Dia"
        } else if sun_y > -0.18 {
            if self.sun_angle_rad.cos() >= 0.0 {
                "Amanhecer"
            } else {
                "Entardecer"
            }
        } else {
            "Noite"
        }
    }
}

pub struct SkyRenderer {
    shader: ShaderProgram,
    vao: u32,
}

impl SkyRenderer {
    pub fn new() -> Self {
        let shader = ShaderProgram::new(SKY_VERT, SKY_FRAG);
        let mut vao = 0;
        unsafe {
            gl::GenVertexArrays(1, &mut vao);
        }
        Self { shader, vao }
    }

    pub fn draw(&self, view_proj: &Mat4, cam_pos: Vec3, world_time: &WorldTime) {
        let inv_vp = view_proj.inverse();
        let sun = world_time.sun_direction;

        self.shader.bind();
        self.shader.set_mat4("uInvViewProj", &inv_vp.0);
        self.shader
            .set_vec3("uCamPos", [cam_pos.x, cam_pos.y, cam_pos.z]);
        self.shader.set_vec3("uSunDir", [sun.x, sun.y, sun.z]);
        self.shader.set_vec3("uFogColor", world_time.fog_color);
        self.shader
            .set_float("uSkylight", world_time.skylight_intensity);
        self.shader.set_float("uTime", world_time.elapsed);

        unsafe {
            gl::DepthMask(gl::FALSE);
            gl::Disable(gl::CULL_FACE);
            gl::BindVertexArray(self.vao);
            gl::DrawArrays(gl::TRIANGLES, 0, 3);
            gl::BindVertexArray(0);
            gl::Enable(gl::CULL_FACE);
            gl::DepthMask(gl::TRUE);
        }
    }
}

impl Drop for SkyRenderer {
    fn drop(&mut self) {
        unsafe {
            gl::DeleteVertexArrays(1, &self.vao);
        }
    }
}
