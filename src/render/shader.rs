use std::ffi::CString;
use std::ptr;

pub struct ShaderProgram {
    pub id: u32,
}

impl ShaderProgram {
    pub fn new(vert_src: &str, frag_src: &str) -> Self {
        unsafe {
            let vs = Self::compile(gl::VERTEX_SHADER, vert_src);
            let fs = Self::compile(gl::FRAGMENT_SHADER, frag_src);
            let id = gl::CreateProgram();
            gl::AttachShader(id, vs);
            gl::AttachShader(id, fs);
            gl::LinkProgram(id);

            let mut success = 0;
            gl::GetProgramiv(id, gl::LINK_STATUS, &mut success);
            if success == 0 {
                let mut len = 0;
                gl::GetProgramiv(id, gl::INFO_LOG_LENGTH, &mut len);
                let mut buf = vec![0u8; len as usize];
                gl::GetProgramInfoLog(id, len, ptr::null_mut(), buf.as_mut_ptr() as *mut _);
                panic!("Program link error: {}", String::from_utf8_lossy(&buf));
            }

            gl::DeleteShader(vs);
            gl::DeleteShader(fs);
            Self { id }
        }
    }

    unsafe fn compile(kind: u32, src: &str) -> u32 {
        let shader = gl::CreateShader(kind);
        let c_str = CString::new(src).unwrap();
        gl::ShaderSource(shader, 1, &c_str.as_ptr(), ptr::null());
        gl::CompileShader(shader);

        let mut success = 0;
        gl::GetShaderiv(shader, gl::COMPILE_STATUS, &mut success);
        if success == 0 {
            let mut len = 0;
            gl::GetShaderiv(shader, gl::INFO_LOG_LENGTH, &mut len);
            let mut buf = vec![0u8; len as usize];
            gl::GetShaderInfoLog(shader, len, ptr::null_mut(), buf.as_mut_ptr() as *mut _);
            panic!("Shader compile error: {}", String::from_utf8_lossy(&buf));
        }
        shader
    }

    pub fn bind(&self) {
        unsafe { gl::UseProgram(self.id) };
    }

    pub fn set_mat4(&self, name: &str, mat: &[f32; 16]) {
        let c_name = CString::new(name).unwrap();
        unsafe {
            let loc = gl::GetUniformLocation(self.id, c_name.as_ptr());
            gl::UniformMatrix4fv(loc, 1, gl::FALSE, mat.as_ptr());
        }
    }

    pub fn set_int(&self, name: &str, val: i32) {
        let c_name = CString::new(name).unwrap();
        unsafe {
            let loc = gl::GetUniformLocation(self.id, c_name.as_ptr());
            gl::Uniform1i(loc, val);
        }
    }

    pub fn set_float(&self, name: &str, val: f32) {
        let c_name = CString::new(name).unwrap();
        unsafe {
            let loc = gl::GetUniformLocation(self.id, c_name.as_ptr());
            gl::Uniform1f(loc, val);
        }
    }

    pub fn set_vec3(&self, name: &str, v: [f32; 3]) {
        let c_name = CString::new(name).unwrap();
        unsafe {
            let loc = gl::GetUniformLocation(self.id, c_name.as_ptr());
            gl::Uniform3f(loc, v[0], v[1], v[2]);
        }
    }
}

impl Drop for ShaderProgram {
    fn drop(&mut self) {
        unsafe { gl::DeleteProgram(self.id) };
    }
}
