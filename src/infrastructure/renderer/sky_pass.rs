use glam::{Mat3, Mat4, Vec3};
use glow::HasContext;
use image::{ImageBuffer, Rgba, RgbaImage};

use super::gl_utils::link_program;
use super::shaders::{
    CELESTIAL_FRAGMENT_SHADER, CELESTIAL_VERTEX_SHADER, CLOUD_FRAGMENT_SHADER,
    CLOUD_VERTEX_SHADER, SKY_FRAGMENT_SHADER, SKY_VERTEX_SHADER,
};
use super::AtmosphereParams;
use crate::infrastructure::texture_loader::upload_rgba_texture_nearest;

const CLOUD_PERIOD_CELLS: i32 = 32;
const CLOUD_CELL_SIZE: f32 = 12.0;
const CLOUD_ALTITUDE: f32 = 72.0;
const CLOUD_THICKNESS: f32 = 4.0;
pub const CLOUD_TILE_SPAN: f32 = CLOUD_PERIOD_CELLS as f32 * CLOUD_CELL_SIZE; // 384.0
const CLOUD_DRIFT_SPEED: f64 = 0.85; // blocos/segundo para oeste (-X)

const CELESTIAL_TILE_PX: u32 = 32;
const CELESTIAL_COLS: u32 = 5;
const CELESTIAL_ROWS: u32 = 2;

#[repr(C)]
#[derive(Clone, Copy)]
struct CloudVertex {
    pos: [f32; 3],
    shade: f32,
}

#[repr(C)]
#[derive(Clone, Copy)]
struct CelestialVertex {
    pos: [f32; 3],
    uv: [f32; 2],
}

#[derive(Debug, Clone, Copy)]
pub struct SkyParams {
    pub sky_vp: Mat4,
    pub camera_pos: Vec3,
    pub sun_angle: f32,
    pub sun_dir: Vec3,
    pub day_count: u64,
    pub continuous_seconds: f64,
}

pub struct SkyPass {
    sky_program: glow::Program,
    sky_vao: glow::VertexArray,
    _sky_vbo: glow::Buffer,
    sky_u_vp: Option<glow::UniformLocation>,
    sky_u_sky_color: Option<glow::UniformLocation>,
    sky_u_fog_color: Option<glow::UniformLocation>,
    sky_u_sun_dir: Option<glow::UniformLocation>,
    sky_u_star_rot: Option<glow::UniformLocation>,
    sky_u_star_vis: Option<glow::UniformLocation>,

    celestial_program: glow::Program,
    celestial_vao: glow::VertexArray,
    celestial_vbo: glow::Buffer,
    celestial_tex: glow::Texture,
    cel_u_vp: Option<glow::UniformLocation>,
    cel_u_tex: Option<glow::UniformLocation>,
    cel_u_alpha: Option<glow::UniformLocation>,

    cloud_program: glow::Program,
    cloud_vao: glow::VertexArray,
    _cloud_vbo: glow::Buffer,
    cloud_vertex_count: i32,
    cloud_u_mvp: Option<glow::UniformLocation>,
    cloud_u_offset: Option<glow::UniformLocation>,
    cloud_u_cam_pos: Option<glow::UniformLocation>,
    cloud_u_color: Option<glow::UniformLocation>,
    cloud_u_fog_color: Option<glow::UniformLocation>,
    cloud_u_alpha: Option<glow::UniformLocation>,
}

impl SkyPass {
    pub unsafe fn new(gl: &glow::Context) -> Result<Self, String> {
        // 1. Skybox unitário (36 vértices em STATIC_DRAW)
        let sky_program = link_program(gl, SKY_VERTEX_SHADER, SKY_FRAGMENT_SHADER)?;
        let sky_verts = build_skybox_cube_vertices();
        let sky_vao = gl.create_vertex_array()?;
        let sky_vbo = gl.create_buffer()?;
        gl.bind_vertex_array(Some(sky_vao));
        gl.bind_buffer(glow::ARRAY_BUFFER, Some(sky_vbo));
        let sky_bytes = std::slice::from_raw_parts(
            sky_verts.as_ptr() as *const u8,
            std::mem::size_of_val(&sky_verts),
        );
        gl.buffer_data_u8_slice(glow::ARRAY_BUFFER, sky_bytes, glow::STATIC_DRAW);
        gl.enable_vertex_attrib_array(0);
        gl.vertex_attrib_pointer_f32(0, 3, glow::FLOAT, false, 12, 0);
        gl.bind_vertex_array(None);

        // 2. Sol & Lua (atlas procedural 160x64 + VBO dinâmico pequeno de 12 vértices: Sol + Lua)
        let celestial_program =
            link_program(gl, CELESTIAL_VERTEX_SHADER, CELESTIAL_FRAGMENT_SHADER)?;
        let celestial_img = generate_celestial_atlas();
        let celestial_tex = upload_rgba_texture_nearest(gl, &celestial_img)?;
        let celestial_vao = gl.create_vertex_array()?;
        let celestial_vbo = gl.create_buffer()?;
        gl.bind_vertex_array(Some(celestial_vao));
        gl.bind_buffer(glow::ARRAY_BUFFER, Some(celestial_vbo));
        gl.buffer_data_size(
            glow::ARRAY_BUFFER,
            (12 * std::mem::size_of::<CelestialVertex>()) as i32,
            glow::DYNAMIC_DRAW,
        );
        let cel_stride = std::mem::size_of::<CelestialVertex>() as i32;
        gl.enable_vertex_attrib_array(0);
        gl.vertex_attrib_pointer_f32(0, 3, glow::FLOAT, false, cel_stride, 0);
        gl.enable_vertex_attrib_array(1);
        gl.vertex_attrib_pointer_f32(1, 2, glow::FLOAT, false, cel_stride, 12);
        gl.bind_vertex_array(None);

        // 3. Nuvens 3D padrão Minecraft (malha periódica pré-gerada em STATIC_DRAW)
        let cloud_program = link_program(gl, CLOUD_VERTEX_SHADER, CLOUD_FRAGMENT_SHADER)?;
        let cloud_verts = build_cloud_mesh_vertices();
        let cloud_vao = gl.create_vertex_array()?;
        let cloud_vbo = gl.create_buffer()?;
        gl.bind_vertex_array(Some(cloud_vao));
        gl.bind_buffer(glow::ARRAY_BUFFER, Some(cloud_vbo));
        let cloud_bytes = std::slice::from_raw_parts(
            cloud_verts.as_ptr() as *const u8,
            cloud_verts.len() * std::mem::size_of::<CloudVertex>(),
        );
        gl.buffer_data_u8_slice(glow::ARRAY_BUFFER, cloud_bytes, glow::STATIC_DRAW);
        let cloud_stride = std::mem::size_of::<CloudVertex>() as i32;
        gl.enable_vertex_attrib_array(0);
        gl.vertex_attrib_pointer_f32(0, 3, glow::FLOAT, false, cloud_stride, 0);
        gl.enable_vertex_attrib_array(1);
        gl.vertex_attrib_pointer_f32(1, 1, glow::FLOAT, false, cloud_stride, 12);
        gl.bind_vertex_array(None);

        Ok(Self {
            sky_u_vp: gl.get_uniform_location(sky_program, "u_sky_vp"),
            sky_u_sky_color: gl.get_uniform_location(sky_program, "u_sky_color"),
            sky_u_fog_color: gl.get_uniform_location(sky_program, "u_fog_color"),
            sky_u_sun_dir: gl.get_uniform_location(sky_program, "u_sun_dir"),
            sky_u_star_rot: gl.get_uniform_location(sky_program, "u_star_rot"),
            sky_u_star_vis: gl.get_uniform_location(sky_program, "u_star_visibility"),
            sky_program,
            sky_vao,
            _sky_vbo: sky_vbo,

            cel_u_vp: gl.get_uniform_location(celestial_program, "u_sky_vp"),
            cel_u_tex: gl.get_uniform_location(celestial_program, "u_tex"),
            cel_u_alpha: gl.get_uniform_location(celestial_program, "u_alpha"),
            celestial_program,
            celestial_vao,
            celestial_vbo,
            celestial_tex,

            cloud_u_mvp: gl.get_uniform_location(cloud_program, "u_mvp"),
            cloud_u_offset: gl.get_uniform_location(cloud_program, "u_offset"),
            cloud_u_cam_pos: gl.get_uniform_location(cloud_program, "u_camera_pos"),
            cloud_u_color: gl.get_uniform_location(cloud_program, "u_cloud_color"),
            cloud_u_fog_color: gl.get_uniform_location(cloud_program, "u_fog_color"),
            cloud_u_alpha: gl.get_uniform_location(cloud_program, "u_cloud_alpha"),
            cloud_program,
            cloud_vao,
            _cloud_vbo: cloud_vbo,
            cloud_vertex_count: cloud_verts.len() as i32,
        })
    }

    pub unsafe fn draw_sky_and_celestials(
        &self,
        gl: &glow::Context,
        sky: SkyParams,
        atmosphere: AtmosphereParams,
    ) {
        gl.depth_mask(false);
        gl.disable(glow::DEPTH_TEST);
        gl.disable(glow::CULL_FACE);

        // 1. Skybox + gradiente de crepúsculo + estrelas noturnas
        let star_vis = ((0.18 - sky.sun_dir.y) / 0.42).clamp(0.0, 1.0);
        let star_vis = star_vis * star_vis * (3.0 - 2.0 * star_vis);
        let star_rot = Mat3::from_rotation_z(-sky.sun_angle);

        gl.use_program(Some(self.sky_program));
        gl.uniform_matrix_4_f32_slice(self.sky_u_vp.as_ref(), false, &sky.sky_vp.to_cols_array());
        gl.uniform_3_f32(
            self.sky_u_sky_color.as_ref(),
            atmosphere.sky_color.x,
            atmosphere.sky_color.y,
            atmosphere.sky_color.z,
        );
        gl.uniform_3_f32(
            self.sky_u_fog_color.as_ref(),
            atmosphere.fog_color.x,
            atmosphere.fog_color.y,
            atmosphere.fog_color.z,
        );
        gl.uniform_3_f32(
            self.sky_u_sun_dir.as_ref(),
            sky.sun_dir.x,
            sky.sun_dir.y,
            sky.sun_dir.z,
        );
        gl.uniform_matrix_3_f32_slice(
            self.sky_u_star_rot.as_ref(),
            false,
            &star_rot.to_cols_array(),
        );
        gl.uniform_1_f32(self.sky_u_star_vis.as_ref(), star_vis);

        gl.bind_vertex_array(Some(self.sky_vao));
        gl.draw_arrays(glow::TRIANGLES, 0, 36);

        // 2. Sol e Lua (blending aditivo estilo Minecraft)
        gl.enable(glow::BLEND);
        gl.blend_func(glow::SRC_ALPHA, glow::ONE);
        gl.active_texture(glow::TEXTURE0);
        gl.bind_texture(glow::TEXTURE_2D, Some(self.celestial_tex));

        gl.use_program(Some(self.celestial_program));
        gl.uniform_matrix_4_f32_slice(self.cel_u_vp.as_ref(), false, &sky.sky_vp.to_cols_array());
        gl.uniform_1_i32(self.cel_u_tex.as_ref(), 0);
        gl.bind_vertex_array(Some(self.celestial_vao));
        gl.bind_buffer(glow::ARRAY_BUFFER, Some(self.celestial_vbo));

        // Sol + Lua enviados em um único upload (evita stall entre draws)
        let sun_verts = build_celestial_quad(sky.sun_dir, 0.165, celestial_tile_uv(0, 0));
        let moon_phase = ((sky.day_count.saturating_sub(1)) % 8) as u32;
        let moon_col = 1 + (moon_phase % 4);
        let moon_row = moon_phase / 4;
        let moon_alpha = 0.25 + 0.75 * star_vis;
        let moon_verts =
            build_celestial_quad(-sky.sun_dir, 0.135, celestial_tile_uv(moon_col, moon_row));

        let mut cel_batch = [CelestialVertex {
            pos: [0.0; 3],
            uv: [0.0; 2],
        }; 12];
        cel_batch[..6].copy_from_slice(&sun_verts);
        cel_batch[6..].copy_from_slice(&moon_verts);
        let cel_bytes = std::slice::from_raw_parts(
            cel_batch.as_ptr() as *const u8,
            std::mem::size_of_val(&cel_batch),
        );
        gl.buffer_data_u8_slice(glow::ARRAY_BUFFER, cel_bytes, glow::DYNAMIC_DRAW);

        // Desenha Sol
        gl.uniform_1_f32(self.cel_u_alpha.as_ref(), 1.0);
        gl.draw_arrays(glow::TRIANGLES, 0, 6);

        // Desenha Lua
        gl.uniform_1_f32(self.cel_u_alpha.as_ref(), moon_alpha);
        gl.draw_arrays(glow::TRIANGLES, 6, 6);

        gl.disable(glow::BLEND);
        gl.enable(glow::CULL_FACE);
        gl.enable(glow::DEPTH_TEST);
        gl.depth_mask(true);
    }

    pub unsafe fn draw_clouds(
        &self,
        gl: &glow::Context,
        mvp: Mat4,
        sky: SkyParams,
        atmosphere: AtmosphereParams,
    ) {
        if self.cloud_vertex_count == 0 {
            return;
        }

        // Deslocamento contínuo em f64 módulo CLOUD_TILE_SPAN para evitar perda de precisão e saltos
        let span = CLOUD_TILE_SPAN as f64;
        let drift_x = (sky.continuous_seconds * CLOUD_DRIFT_SPEED).rem_euclid(span);
        let cam_shifted_x = (sky.camera_pos.x as f64) + drift_x;
        let snap_x = ((cam_shifted_x / span).round() * span - drift_x) as f32;
        let snap_z = ((sky.camera_pos.z as f64 / span).round() * span) as f32;

        // Cor das nuvens acompanha o ciclo dia / crepúsculo / noite
        let day_cloud = Vec3::new(0.98, 0.99, 1.00);
        let night_cloud = Vec3::new(0.15, 0.18, 0.30);
        let twilight_cloud = Vec3::new(1.00, 0.68, 0.46);
        let twilight = (1.0 - (sky.sun_dir.y.abs() / 0.32).min(1.0)).powi(2);
        let cloud_color = night_cloud
            .lerp(day_cloud, atmosphere.daylight)
            .lerp(twilight_cloud, twilight * 0.65);

        gl.use_program(Some(self.cloud_program));
        gl.uniform_matrix_4_f32_slice(self.cloud_u_mvp.as_ref(), false, &mvp.to_cols_array());
        gl.uniform_3_f32(self.cloud_u_offset.as_ref(), snap_x, 0.0, snap_z);
        gl.uniform_3_f32(
            self.cloud_u_cam_pos.as_ref(),
            sky.camera_pos.x,
            sky.camera_pos.y,
            sky.camera_pos.z,
        );
        gl.uniform_3_f32(
            self.cloud_u_color.as_ref(),
            cloud_color.x,
            cloud_color.y,
            cloud_color.z,
        );
        gl.uniform_3_f32(
            self.cloud_u_fog_color.as_ref(),
            atmosphere.fog_color.x,
            atmosphere.fog_color.y,
            atmosphere.fog_color.z,
        );
        gl.uniform_1_f32(self.cloud_u_alpha.as_ref(), 0.84);

        gl.bind_vertex_array(Some(self.cloud_vao));

        // 2 passadas (depth pre-pass + color pass) eliminam sobreposição/double-blending interno
        gl.color_mask(false, false, false, false);
        gl.depth_mask(true);
        gl.depth_func(glow::LESS);
        gl.draw_arrays(glow::TRIANGLES, 0, self.cloud_vertex_count);

        gl.color_mask(true, true, true, true);
        gl.depth_func(glow::EQUAL);
        gl.depth_mask(false);
        gl.enable(glow::BLEND);
        gl.blend_func(glow::SRC_ALPHA, glow::ONE_MINUS_SRC_ALPHA);
        gl.draw_arrays(glow::TRIANGLES, 0, self.cloud_vertex_count);

        gl.disable(glow::BLEND);
        gl.depth_func(glow::LESS);
        gl.depth_mask(true);
    }
}

fn build_skybox_cube_vertices() -> [f32; 108] {
    #[rustfmt::skip]
    let verts: [f32; 108] = [
        // -Z
        -1.0,  1.0, -1.0,  -1.0, -1.0, -1.0,   1.0, -1.0, -1.0,
         1.0, -1.0, -1.0,   1.0,  1.0, -1.0,  -1.0,  1.0, -1.0,
        // -X
        -1.0, -1.0,  1.0,  -1.0, -1.0, -1.0,  -1.0,  1.0, -1.0,
        -1.0,  1.0, -1.0,  -1.0,  1.0,  1.0,  -1.0, -1.0,  1.0,
        // +X
         1.0, -1.0, -1.0,   1.0, -1.0,  1.0,   1.0,  1.0,  1.0,
         1.0,  1.0,  1.0,   1.0,  1.0, -1.0,   1.0, -1.0, -1.0,
        // +Z
        -1.0, -1.0,  1.0,  -1.0,  1.0,  1.0,   1.0,  1.0,  1.0,
         1.0,  1.0,  1.0,   1.0, -1.0,  1.0,  -1.0, -1.0,  1.0,
        // +Y
        -1.0,  1.0, -1.0,   1.0,  1.0, -1.0,   1.0,  1.0,  1.0,
         1.0,  1.0,  1.0,  -1.0,  1.0,  1.0,  -1.0,  1.0, -1.0,
        // -Y
        -1.0, -1.0, -1.0,  -1.0, -1.0,  1.0,   1.0, -1.0, -1.0,
         1.0, -1.0, -1.0,  -1.0, -1.0,  1.0,   1.0, -1.0,  1.0,
    ];
    verts
}

#[inline]
fn celestial_tile_uv(col: u32, row: u32) -> [f32; 4] {
    let u0 = col as f32 / CELESTIAL_COLS as f32;
    let u1 = (col + 1) as f32 / CELESTIAL_COLS as f32;
    let v0 = row as f32 / CELESTIAL_ROWS as f32;
    let v1 = (row + 1) as f32 / CELESTIAL_ROWS as f32;
    [u0, v0, u1, v1]
}

fn build_celestial_quad(dir: Vec3, half_size: f32, uv_rect: [f32; 4]) -> [CelestialVertex; 6] {
    let forward = dir.normalize();
    // O sol/lua orbitam no plano XY (Z = 0), então Vec3::Z é sempre ortogonal sem singularidade no zênite.
    let right = Vec3::Z * half_size;
    let up = right.cross(forward).normalize() * half_size;

    let c = forward;
    let p0 = (c - right - up).to_array();
    let p1 = (c + right - up).to_array();
    let p2 = (c + right + up).to_array();
    let p3 = (c - right + up).to_array();

    let [u0, v0, u1, v1] = uv_rect;
    [
        CelestialVertex {
            pos: p0,
            uv: [u0, v1],
        },
        CelestialVertex {
            pos: p1,
            uv: [u1, v1],
        },
        CelestialVertex {
            pos: p2,
            uv: [u1, v0],
        },
        CelestialVertex {
            pos: p2,
            uv: [u1, v0],
        },
        CelestialVertex {
            pos: p3,
            uv: [u0, v0],
        },
        CelestialVertex {
            pos: p0,
            uv: [u0, v1],
        },
    ]
}

#[inline]
fn hash_2d_periodic(ix: i32, iz: i32, period: i32, seed: u32) -> f32 {
    let x = ix.rem_euclid(period) as u32;
    let z = iz.rem_euclid(period) as u32;
    let mut h = x.wrapping_mul(374_761_393)
        ^ z.wrapping_mul(668_265_263)
        ^ seed.wrapping_mul(2_246_822_519);
    h = (h ^ (h >> 13)).wrapping_mul(1_274_126_177);
    h ^= h >> 16;
    (h & 0x00FF_FFFF) as f32 / 16_777_215.0
}

fn periodic_value_noise(x: f32, z: f32, period: i32, seed: u32) -> f32 {
    let fx = x.floor();
    let fz = z.floor();
    let ix = fx as i32;
    let iz = fz as i32;
    let tx = x - fx;
    let tz = z - fz;
    let sx = tx * tx * (3.0 - 2.0 * tx);
    let sz = tz * tz * (3.0 - 2.0 * tz);

    let v00 = hash_2d_periodic(ix, iz, period, seed);
    let v10 = hash_2d_periodic(ix + 1, iz, period, seed);
    let v01 = hash_2d_periodic(ix, iz + 1, period, seed);
    let v11 = hash_2d_periodic(ix + 1, iz + 1, period, seed);

    let a = v00 + (v10 - v00) * sx;
    let b = v01 + (v11 - v01) * sx;
    a + (b - a) * sz
}

#[inline]
fn is_cloud_cell(cx: i32, cz: i32) -> bool {
    let gx = cx.rem_euclid(CLOUD_PERIOD_CELLS) as f32;
    let gz = cz.rem_euclid(CLOUD_PERIOD_CELLS) as f32;
    // Oitava grossa (período 8) + detalhe fino (período 16), ambas divisoras de 32
    let n1 = periodic_value_noise(gx * 0.25, gz * 0.25, 8, 101);
    let n2 = periodic_value_noise(gx * 0.5, gz * 0.5, 16, 202);
    (n1 * 0.72 + n2 * 0.28) > 0.535
}

fn push_cloud_quad(verts: &mut Vec<CloudVertex>, corners: [[f32; 3]; 4], shade: f32) {
    const TRI_ORDER: [usize; 6] = [0, 1, 2, 2, 3, 0];
    for &idx in &TRI_ORDER {
        verts.push(CloudVertex {
            pos: corners[idx],
            shade,
        });
    }
}

/// Constrói a malha 3D de nuvens cobrindo `[-CLOUD_TILE_SPAN, +CLOUD_TILE_SPAN]`
/// com culling de faces internas entre células vizinhas.
fn build_cloud_mesh_vertices() -> Vec<CloudVertex> {
    let half_cells = CLOUD_PERIOD_CELLS; // 32 para cada lado -> 64x64 células cobrindo [-384, +384]
    let mut verts = Vec::with_capacity(28_000);
    let y0 = CLOUD_ALTITUDE;
    let y1 = CLOUD_ALTITUDE + CLOUD_THICKNESS;

    for cz in -half_cells..half_cells {
        for cx in -half_cells..half_cells {
            if !is_cloud_cell(cx, cz) {
                continue;
            }
            let x0 = cx as f32 * CLOUD_CELL_SIZE;
            let x1 = x0 + CLOUD_CELL_SIZE;
            let z0 = cz as f32 * CLOUD_CELL_SIZE;
            let z1 = z0 + CLOUD_CELL_SIZE;

            // Top (+Y)
            push_cloud_quad(
                &mut verts,
                [[x0, y1, z1], [x1, y1, z1], [x1, y1, z0], [x0, y1, z0]],
                1.0,
            );
            // Bottom (-Y)
            push_cloud_quad(
                &mut verts,
                [[x0, y0, z0], [x1, y0, z0], [x1, y0, z1], [x0, y0, z1]],
                0.74,
            );
            // +X
            if !is_cloud_cell(cx + 1, cz) {
                push_cloud_quad(
                    &mut verts,
                    [[x1, y0, z1], [x1, y0, z0], [x1, y1, z0], [x1, y1, z1]],
                    0.86,
                );
            }
            // -X
            if !is_cloud_cell(cx - 1, cz) {
                push_cloud_quad(
                    &mut verts,
                    [[x0, y0, z0], [x0, y0, z1], [x0, y1, z1], [x0, y1, z0]],
                    0.86,
                );
            }
            // +Z
            if !is_cloud_cell(cx, cz + 1) {
                push_cloud_quad(
                    &mut verts,
                    [[x0, y0, z1], [x1, y0, z1], [x1, y1, z1], [x0, y1, z1]],
                    0.82,
                );
            }
            // -Z
            if !is_cloud_cell(cx, cz - 1) {
                push_cloud_quad(
                    &mut verts,
                    [[x1, y0, z0], [x0, y0, z0], [x0, y1, z0], [x1, y1, z0]],
                    0.82,
                );
            }
        }
    }

    verts
}

/// Gera o atlas procedural `160x64` com o Sol quadrado (`tile 0,0`) e as 8 fases da Lua (`tiles 1..4, 0..1`).
fn generate_celestial_atlas() -> RgbaImage {
    let w = CELESTIAL_COLS * CELESTIAL_TILE_PX;
    let h = CELESTIAL_ROWS * CELESTIAL_TILE_PX;
    let mut img: RgbaImage = ImageBuffer::from_pixel(w, h, Rgba([0, 0, 0, 0]));

    // 1. Sol quadrado estilo Minecraft no tile (0, 0)
    for py in 0..CELESTIAL_TILE_PX {
        for px in 0..CELESTIAL_TILE_PX {
            let dx = (px as i32 - 15).abs().max((px as i32 - 16).abs());
            let dy = (py as i32 - 15).abs().max((py as i32 - 16).abs());
            let cheb = dx.max(dy);
            let color = if cheb <= 4 {
                Rgba([255, 253, 230, 255])
            } else if cheb <= 7 {
                Rgba([255, 242, 165, 255])
            } else if cheb <= 9 {
                Rgba([255, 206, 92, 240])
            } else if cheb <= 14 {
                let falloff = 1.0 - (cheb - 9) as f32 / 6.0;
                let a = (falloff * falloff * 145.0) as u8;
                Rgba([255, 175, 70, a])
            } else {
                Rgba([0, 0, 0, 0])
            };
            img.put_pixel(px, py, color);
        }
    }

    // 2. 8 Fases da Lua estilo Minecraft nos tiles (1..4, 0..1)
    for phase in 0..8_u32 {
        let col = 1 + (phase % 4);
        let row = phase / 4;
        let ox = col * CELESTIAL_TILE_PX;
        let oy = row * CELESTIAL_TILE_PX;

        for py in 0..CELESTIAL_TILE_PX {
            for px in 0..CELESTIAL_TILE_PX {
                // Corpo quadrado central 12x12 (px, py em 10..22)
                let in_body = (10..22).contains(&px) && (10..22).contains(&py);
                if in_body {
                    let lx = px - 10; // 0..12
                    let ly = py - 10; // 0..12
                    let lit = match phase {
                        0 => true,            // Cheia
                        1 => lx >= 3,         // Minguante gibosa
                        2 => lx >= 6,         // Quarto minguante
                        3 => lx >= 9,         // Minguante crescente
                        4 => false,           // Lua nova
                        5 => lx < 3,          // Crescente
                        6 => lx < 6,          // Quarto crescente
                        _ => lx < 9,          // Gibosa crescente
                    };

                    if lit {
                        // Pequenas manchas de crateras sutis
                        let crater = ((lx == 2 || lx == 3) && (ly == 3 || ly == 4))
                            || ((lx == 7 || lx == 8) && (ly == 7 || ly == 8))
                            || (lx == 5 && ly == 2);
                        let c = if crater {
                            Rgba([192, 202, 224, 255])
                        } else if lx == 0 || lx == 11 || ly == 0 || ly == 11 {
                            Rgba([212, 220, 240, 255])
                        } else {
                            Rgba([238, 243, 255, 255])
                        };
                        img.put_pixel(ox + px, oy + py, c);
                    } else {
                        img.put_pixel(ox + px, oy + py, Rgba([42, 48, 70, 75]));
                    }
                } else {
                    // Halo lunar suave ao redor do disco
                    let dx = (px as i32 - 15).abs().max((px as i32 - 16).abs());
                    let dy = (py as i32 - 15).abs().max((py as i32 - 16).abs());
                    let cheb = dx.max(dy);
                    if cheb <= 11 && phase != 4 {
                        let falloff = 1.0 - (cheb - 6) as f32 / 6.0;
                        let a = (falloff.max(0.0) * 58.0) as u8;
                        img.put_pixel(ox + px, oy + py, Rgba([180, 198, 235, a]));
                    }
                }
            }
        }
    }

    img
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cloud_grid_tiles_seamlessly_and_generates_mesh() {
        for z in 0..CLOUD_PERIOD_CELLS {
            for x in 0..CLOUD_PERIOD_CELLS {
                assert_eq!(
                    is_cloud_cell(x, z),
                    is_cloud_cell(x + CLOUD_PERIOD_CELLS, z + CLOUD_PERIOD_CELLS)
                );
            }
        }
        let verts = build_cloud_mesh_vertices();
        assert!(!verts.is_empty());
        assert_eq!(verts.len() % 6, 0);
    }

    #[test]
    fn celestial_atlas_has_valid_sun_and_moon_phases() {
        let img = generate_celestial_atlas();
        assert_eq!(
            (img.width(), img.height()),
            (CELESTIAL_COLS * CELESTIAL_TILE_PX, CELESTIAL_ROWS * CELESTIAL_TILE_PX)
        );
        // Centro do Sol deve ser totalmente opaco e claro
        assert_eq!(img.get_pixel(16, 16).0[3], 255);
        // Centro da Lua cheia (tile 1, 0 -> x=48, y=16) deve ser opaco
        assert_eq!(img.get_pixel(CELESTIAL_TILE_PX + 16, 16).0[3], 255);
    }
}
