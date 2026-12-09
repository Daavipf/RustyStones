use glow::HasContext;

use super::hud_primitives::HudVertex;
use crate::application::mesher::Vertex;

pub struct GpuMesh {
    pub vao: glow::VertexArray,
    pub vbo: glow::Buffer,
    pub ebo: glow::Buffer,
    pub index_count: i32,
}

pub unsafe fn compile_shader(
    gl: &glow::Context,
    kind: u32,
    src: &str,
) -> Result<glow::Shader, String> {
    let shader = gl.create_shader(kind)?;
    gl.shader_source(shader, src);
    gl.compile_shader(shader);
    if !gl.get_shader_compile_status(shader) {
        return Err(gl.get_shader_info_log(shader));
    }
    Ok(shader)
}

pub unsafe fn link_program(
    gl: &glow::Context,
    vs_src: &str,
    fs_src: &str,
) -> Result<glow::Program, String> {
    let program = gl.create_program()?;
    let vs = compile_shader(gl, glow::VERTEX_SHADER, vs_src)?;
    let fs = compile_shader(gl, glow::FRAGMENT_SHADER, fs_src)?;
    gl.attach_shader(program, vs);
    gl.attach_shader(program, fs);
    gl.link_program(program);
    gl.delete_shader(vs);
    gl.delete_shader(fs);
    if !gl.get_program_link_status(program) {
        return Err(gl.get_program_info_log(program));
    }
    Ok(program)
}

/// Configura o layout de atributos 3D (`Vertex`) no VAO atualmente vinculado.
/// Reutilizado por `drop_vao` (drops/mobs) e `upload_chunk_mesh`.
pub unsafe fn configure_vertex_attribs(gl: &glow::Context) {
    let stride = std::mem::size_of::<Vertex>() as i32;
    gl.enable_vertex_attrib_array(0);
    gl.vertex_attrib_pointer_f32(0, 3, glow::FLOAT, false, stride, 0);
    gl.enable_vertex_attrib_array(1);
    gl.vertex_attrib_pointer_f32(1, 1, glow::FLOAT, false, stride, 12);
    gl.enable_vertex_attrib_array(2);
    gl.vertex_attrib_pointer_f32(2, 2, glow::FLOAT, false, stride, 16);
    gl.enable_vertex_attrib_array(3);
    gl.vertex_attrib_pointer_f32(3, 2, glow::FLOAT, false, stride, 24);
    gl.enable_vertex_attrib_array(4);
    gl.vertex_attrib_pointer_f32(4, 1, glow::FLOAT, false, stride, 32);
    gl.enable_vertex_attrib_array(5);
    gl.vertex_attrib_pointer_f32(5, 1, glow::FLOAT, false, stride, 36);
    gl.enable_vertex_attrib_array(6);
    gl.vertex_attrib_pointer_f32(6, 3, glow::FLOAT, false, stride, 40);
}

pub unsafe fn configure_hud_attribs(gl: &glow::Context) {
    let stride = std::mem::size_of::<HudVertex>() as i32;
    gl.enable_vertex_attrib_array(0);
    gl.vertex_attrib_pointer_f32(0, 2, glow::FLOAT, false, stride, 0);
    gl.enable_vertex_attrib_array(1);
    gl.vertex_attrib_pointer_f32(1, 2, glow::FLOAT, false, stride, 8);
    gl.enable_vertex_attrib_array(2);
    gl.vertex_attrib_pointer_f32(2, 4, glow::FLOAT, false, stride, 16);
    gl.enable_vertex_attrib_array(3);
    gl.vertex_attrib_pointer_f32(3, 1, glow::FLOAT, false, stride, 32);
}

pub unsafe fn create_selection_box(
    gl: &glow::Context,
) -> Result<(glow::VertexArray, glow::Buffer), String> {
    let min = -0.002_f32;
    let max = 1.002_f32;
    #[rustfmt::skip]
    let box_vertices: [f32; 72] = [
        min, min, min,  max, min, min,   max, min, min,  max, min, max,
        max, min, max,  min, min, max,   min, min, max,  min, min, min,
        min, max, min,  max, max, min,   max, max, min,  max, max, max,
        max, max, max,  min, max, max,   min, max, max,  min, max, min,
        min, min, min,  min, max, min,   max, min, min,  max, max, min,
        max, min, max,  max, max, max,   min, min, max,  min, max, max,
    ];

    let vao = gl.create_vertex_array()?;
    let vbo = gl.create_buffer()?;
    gl.bind_vertex_array(Some(vao));
    gl.bind_buffer(glow::ARRAY_BUFFER, Some(vbo));
    let bytes = std::slice::from_raw_parts(
        box_vertices.as_ptr() as *const u8,
        std::mem::size_of_val(&box_vertices),
    );
    gl.buffer_data_u8_slice(glow::ARRAY_BUFFER, bytes, glow::STATIC_DRAW);
    gl.enable_vertex_attrib_array(0);
    gl.vertex_attrib_pointer_f32(0, 3, glow::FLOAT, false, 12, 0);
    gl.bind_vertex_array(None);
    gl.line_width(1.0);
    Ok((vao, vbo))
}
