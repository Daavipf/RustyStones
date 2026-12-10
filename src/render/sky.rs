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
    float sunsetFactor = exp(-pow((sunHeight - 0.02) * 5.5, 2.0));

    // Gradiente Rayleigh + Mie do céu
    vec3 dayZenith   = vec3(0.20, 0.48, 0.88);
    vec3 dayHorizon  = vec3(0.62, 0.82, 0.96);
    vec3 nightZenith = vec3(0.015, 0.025, 0.06);
    vec3 nightHoriz  = vec3(0.04, 0.06, 0.12);
    vec3 sunsetTint  = vec3(0.96, 0.42, 0.16);

    vec3 zenith  = mix(nightZenith, dayZenith, dayFactor);
    vec3 horizon = mix(nightHoriz, dayHorizon, dayFactor);
    horizon = mix(horizon, sunsetTint, sunsetFactor * 0.65);

    float upFactor = clamp(rayDir.y, 0.0, 1.0);
    vec3 skyColor = mix(horizon, zenith, pow(upFactor, 0.55));

    // Dispersão frontal ao redor do sol
    float sunDot = max(dot(rayDir, uSunDir), 0.0);
    skyColor += mix(vec3(1.0, 0.45, 0.15), vec3(1.0, 0.92, 0.72), dayFactor)
                * pow(sunDot, 12.0) * 0.35;

    // Disco solar e halo
    float sunDisk = smoothstep(0.9985, 0.9993, dot(rayDir, uSunDir));
    skyColor += vec3(1.6, 1.45, 1.15) * sunDisk;

    // Disco lunar oposto ao sol
    vec3 moonDir = -uSunDir;
    float moonDisk = smoothstep(0.9988, 0.9994, dot(rayDir, moonDir));
    skyColor += vec3(0.75, 0.85, 1.05) * moonDisk * (1.0 - dayFactor * 0.7);

    // Estrelas noturnas
    if (dayFactor < 0.45 && rayDir.y > 0.05) {
        vec2 starGrid = floor((rayDir.xz / (rayDir.y + 0.35)) * 140.0);
        float starVal = hash21(starGrid);
        if (starVal > 0.994) {
            float twinkle = 0.65 + 0.35 * sin(uTime * 3.0 + starVal * 100.0);
            skyColor += vec3(0.85, 0.90, 1.0) * twinkle * (1.0 - dayFactor * 2.2);
        }
    }

    // Camada de nuvens volumétricas/planas em y = 96.0
    if (rayDir.y > 0.03) {
        float cloudPlaneY = 96.0;
        float t = (cloudPlaneY - uCamPos.y) / rayDir.y;
        if (t > 0.0 && t < 1800.0) {
            vec2 cloudUv = (uCamPos.xz + rayDir.xz * t) * 0.008 + vec2(uTime * 0.012, uTime * 0.004);
            float density = fbmClouds(cloudUv);
            float detail  = fbmClouds(cloudUv * 2.4 - vec2(uTime * 0.006, 0.0));
            float coverage = smoothstep(0.50, 0.76, density * 0.8 + detail * 0.25);

            // Auto-sombreamento volumétrico simples nas nuvens
            float lightSample = fbmClouds(cloudUv + uSunDir.xz * 0.035);
            float selfShadow = clamp(0.72 + (density - lightSample) * 1.4, 0.45, 1.1);

            vec3 cloudLit = mix(vec3(0.14, 0.17, 0.25), vec3(0.98, 0.97, 0.95), dayFactor);
            cloudLit = mix(cloudLit, vec3(1.0, 0.62, 0.38), sunsetFactor * 0.55);
            cloudLit *= selfShadow;

            float distFade = exp(-t * 0.0012);
            skyColor = mix(skyColor, cloudLit, coverage * 0.82 * distFade);
        }
    }

    // Abaixo do horizonte mistura suavemente com a cor do horizonte
    if (rayDir.y < 0.0) {
        skyColor = mix(horizon, horizon * 0.65, clamp(-rayDir.y * 3.0, 0.0, 1.0));
    }

    FragColor = vec4(skyColor, 1.0);
}
"#;

pub struct SkyState {
    pub time_of_day: f32, // 0.0..1.0 (0.25 = meio-dia, 0.75 = meia-noite)
    pub day_speed: f32,
    pub elapsed: f32,
}

impl Default for SkyState {
    fn default() -> Self {
        Self {
            time_of_day: 0.22, // Manhã clara inicial
            day_speed: 1.0 / 360.0,
            elapsed: 0.0,
        }
    }
}

impl SkyState {
    pub fn sun_direction(&self) -> Vec3 {
        let angle = self.time_of_day * std::f32::consts::TAU;
        Vec3::new(angle.cos() * 0.85, angle.sin(), 0.35).normalize()
    }

    pub fn daylight_factor(&self) -> f32 {
        let sun_y = self.sun_direction().y;
        ((sun_y + 0.22) / 0.50).clamp(0.15, 1.0)
    }

    pub fn horizon_color(&self) -> [f32; 3] {
        let sun_y = self.sun_direction().y;
        let day = ((sun_y + 0.22) / 0.50).clamp(0.0, 1.0);
        let sunset = (-((sun_y - 0.02) * 5.5).powi(2)).exp() * 0.65;

        let r = (0.04 * (1.0 - day) + 0.62 * day) * (1.0 - sunset) + 0.96 * sunset;
        let g = (0.06 * (1.0 - day) + 0.82 * day) * (1.0 - sunset) + 0.42 * sunset;
        let b = (0.12 * (1.0 - day) + 0.96 * day) * (1.0 - sunset) + 0.16 * sunset;
        [r, g, b]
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

    pub fn draw(&self, view_proj: &Mat4, cam_pos: Vec3, sky: &SkyState) {
        let inv_vp = view_proj.inverse();
        let sun = sky.sun_direction();

        self.shader.bind();
        self.shader.set_mat4("uInvViewProj", &inv_vp.0);
        self.shader
            .set_vec3("uCamPos", [cam_pos.x, cam_pos.y, cam_pos.z]);
        self.shader.set_vec3("uSunDir", [sun.x, sun.y, sun.z]);
        self.shader.set_float("uTime", sky.elapsed);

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
