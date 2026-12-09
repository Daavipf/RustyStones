use glam::{IVec3, Mat4};
use glow::HasContext;

use crate::application::mesher::{ChunkMesh, Vertex};
use crate::domain::chunk::ChunkCoord;

use super::gl_utils::{configure_vertex_attribs, GpuMesh};
use super::{AtmosphereParams, GlRenderer};

impl GlRenderer {
    pub unsafe fn upload_chunk_mesh(
        &mut self,
        gl: &glow::Context,
        coord: ChunkCoord,
        mesh: &ChunkMesh,
    ) {
        self.remove_chunk_mesh(gl, coord);
        if mesh.indices.is_empty() {
            return;
        }

        let vao = gl.create_vertex_array().unwrap();
        let vbo = gl.create_buffer().unwrap();
        let ebo = gl.create_buffer().unwrap();

        gl.bind_vertex_array(Some(vao));
        gl.bind_buffer(glow::ARRAY_BUFFER, Some(vbo));
        let vertex_bytes = std::slice::from_raw_parts(
            mesh.vertices.as_ptr() as *const u8,
            mesh.vertices.len() * std::mem::size_of::<Vertex>(),
        );
        gl.buffer_data_u8_slice(glow::ARRAY_BUFFER, vertex_bytes, glow::STATIC_DRAW);

        gl.bind_buffer(glow::ELEMENT_ARRAY_BUFFER, Some(ebo));
        let index_bytes = std::slice::from_raw_parts(
            mesh.indices.as_ptr() as *const u8,
            mesh.indices.len() * std::mem::size_of::<u32>(),
        );
        gl.buffer_data_u8_slice(glow::ELEMENT_ARRAY_BUFFER, index_bytes, glow::STATIC_DRAW);

        configure_vertex_attribs(gl);
        gl.bind_vertex_array(None);

        self.meshes.insert(
            coord,
            GpuMesh {
                vao,
                vbo,
                ebo,
                index_count: mesh.indices.len() as i32,
            },
        );
    }

    pub unsafe fn remove_chunk_mesh(&mut self, gl: &glow::Context, coord: ChunkCoord) {
        if let Some(gpu) = self.meshes.remove(&coord) {
            gl.delete_vertex_array(gpu.vao);
            gl.delete_buffer(gpu.vbo);
            gl.delete_buffer(gpu.ebo);
        }
    }

    /// Libera todos os VAOs, VBOs e EBOs de chunks atualmente alocados na GPU.
    pub unsafe fn clear_all_chunk_meshes(&mut self, gl: &glow::Context) {
        for (_, gpu) in self.meshes.drain() {
            gl.delete_vertex_array(gpu.vao);
            gl.delete_buffer(gpu.vbo);
            gl.delete_buffer(gpu.ebo);
        }
    }

    pub(super) unsafe fn draw_chunks(
        &self,
        gl: &glow::Context,
        mvp: Mat4,
        atmosphere: AtmosphereParams,
    ) {
        gl.active_texture(glow::TEXTURE0);
        gl.bind_texture(glow::TEXTURE_2D, Some(self.atlas.texture));

        gl.depth_func(glow::LEQUAL);
        gl.enable(glow::POLYGON_OFFSET_FILL);
        gl.polygon_offset(-1.0, -1.0);

        gl.use_program(Some(self.program));
        gl.uniform_1_i32(self.u_atlas_loc.as_ref(), 0);
        gl.uniform_matrix_4_f32_slice(self.u_mvp_loc.as_ref(), false, &mvp.to_cols_array());
        gl.uniform_1_f32(self.u_daylight_loc.as_ref(), atmosphere.daylight);
        gl.uniform_3_f32(
            self.u_sky_color_loc.as_ref(),
            atmosphere.sky_color.x,
            atmosphere.sky_color.y,
            atmosphere.sky_color.z,
        );
        gl.uniform_3_f32(
            self.u_fog_color_loc.as_ref(),
            atmosphere.fog_color.x,
            atmosphere.fog_color.y,
            atmosphere.fog_color.z,
        );

        for gpu in self.meshes.values() {
            gl.bind_vertex_array(Some(gpu.vao));
            gl.draw_elements(glow::TRIANGLES, gpu.index_count, glow::UNSIGNED_INT, 0);
        }

        gl.disable(glow::POLYGON_OFFSET_FILL);
        gl.depth_func(glow::LESS);
    }

    pub(super) unsafe fn draw_selection_wireframe(
        &self,
        gl: &glow::Context,
        mvp: Mat4,
        pos: IVec3,
    ) {
        let box_mvp = mvp * Mat4::from_translation(pos.as_vec3());
        gl.use_program(Some(self.line_program));
        gl.uniform_matrix_4_f32_slice(
            self.line_u_mvp_loc.as_ref(),
            false,
            &box_mvp.to_cols_array(),
        );
        gl.bind_vertex_array(Some(self.box_vao));
        gl.draw_arrays(glow::LINES, 0, 24);
    }
}
