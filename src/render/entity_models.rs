use crate::math::{Mat4, Vec3};
use crate::render::{ChunkMesh, Vertex};

pub const SKIN_ATLAS_SIZE: usize = 256;
pub const SKIN_SIZE: usize = 64;

#[repr(u8)]
#[derive(Copy, Clone, Eq, PartialEq, Debug)]
pub enum SkinId {
    Player = 0,
    Pig = 1,
    Sheep = 2,
    Zombie = 3,
}

impl SkinId {
    #[inline]
    pub fn origin_px(self) -> (usize, usize) {
        match self {
            Self::Player => (0, 0),
            Self::Pig => (64, 0),
            Self::Sheep => (128, 0),
            Self::Zombie => (192, 0),
        }
    }
}

pub struct SkinAtlas {
    pub texture_id: u32,
}

impl SkinAtlas {
    pub fn new() -> Self {
        let mut pixels = vec![0u8; SKIN_ATLAS_SIZE * SKIN_ATLAS_SIZE * 4];

        for skin in [SkinId::Player, SkinId::Pig, SkinId::Sheep, SkinId::Zombie] {
            paint_skin(&mut pixels, skin);
        }

        let mut texture_id = 0;
        unsafe {
            gl::GenTextures(1, &mut texture_id);
            gl::BindTexture(gl::TEXTURE_2D, texture_id);
            gl::TexImage2D(
                gl::TEXTURE_2D,
                0,
                gl::RGBA8 as i32,
                SKIN_ATLAS_SIZE as i32,
                SKIN_ATLAS_SIZE as i32,
                0,
                gl::RGBA,
                gl::UNSIGNED_BYTE,
                pixels.as_ptr() as *const _,
            );
            gl::TexParameteri(gl::TEXTURE_2D, gl::TEXTURE_MIN_FILTER, gl::NEAREST as i32);
            gl::TexParameteri(gl::TEXTURE_2D, gl::TEXTURE_MAG_FILTER, gl::NEAREST as i32);
            gl::TexParameteri(gl::TEXTURE_2D, gl::TEXTURE_WRAP_S, gl::CLAMP_TO_EDGE as i32);
            gl::TexParameteri(gl::TEXTURE_2D, gl::TEXTURE_WRAP_T, gl::CLAMP_TO_EDGE as i32);
            gl::BindTexture(gl::TEXTURE_2D, 0);
        }

        Self { texture_id }
    }

    pub fn bind(&self, unit: u32) {
        unsafe {
            gl::ActiveTexture(gl::TEXTURE0 + unit);
            gl::BindTexture(gl::TEXTURE_2D, self.texture_id);
        }
    }
}

impl Drop for SkinAtlas {
    fn drop(&mut self) {
        unsafe {
            gl::DeleteTextures(1, &self.texture_id);
        }
    }
}

/// Parte articulada de um modelo 3D voxel com pivô local e malha própria.
pub struct BodyPart {
    pub pivot: Vec3,
    pub mesh: ChunkMesh,
}

/// Modelo 3D articulado completo (cabeça, tronco, braços/pernas).
pub struct RiggedModel {
    pub head: BodyPart,
    pub body: BodyPart,
    pub arm_left: BodyPart,
    pub arm_right: BodyPart,
    pub leg_left: BodyPart,
    pub leg_right: BodyPart,
}

/// Resource global com os modelos 3D articulados e o atlas de skins 64x64.
pub struct RiggedModels {
    pub skin_atlas: SkinAtlas,
    pub player: RiggedModel,
    pub pig: RiggedModel,
    pub sheep: RiggedModel,
    pub zombie: RiggedModel,
}

impl RiggedModels {
    pub fn new() -> Self {
        Self {
            skin_atlas: SkinAtlas::new(),
            player: build_biped_model(SkinId::Player),
            pig: build_pig_model(),
            sheep: build_sheep_model(),
            zombie: build_biped_model(SkinId::Zombie),
        }
    }

    #[inline]
    pub fn get(&self, skin: SkinId) -> &RiggedModel {
        match skin {
            SkinId::Player => &self.player,
            SkinId::Pig => &self.pig,
            SkinId::Sheep => &self.sheep,
            SkinId::Zombie => &self.zombie,
        }
    }
}

/// Constrói um modelo humanoide (1 pixel = 1/16 bloco, altura total = 32 px = 2.0 -> escalado 0.9 = 1.8m).
fn build_biped_model(skin: SkinId) -> RiggedModel {
    let s = 1.8 / 32.0;

    // Cabeça: 8x8x8 px, pivô no pescoço (y = 24 px)
    let head = build_box_part(
        skin,
        Vec3::new(0.0, 24.0 * s, 0.0),
        [-4.0 * s, 0.0, -4.0 * s],
        [4.0 * s, 8.0 * s, 4.0 * s],
        (0, 0),
        (8, 8, 8),
    );

    // Tronco: 8x12x4 px, pivô na cintura (y = 12 px)
    let body = build_box_part(
        skin,
        Vec3::new(0.0, 12.0 * s, 0.0),
        [-4.0 * s, 0.0, -2.0 * s],
        [4.0 * s, 12.0 * s, 2.0 * s],
        (16, 16),
        (8, 12, 4),
    );

    // Braço esquerdo: 4x12x4 px, pivô no ombro (x = +6 px, y = 22 px)
    let arm_left = build_box_part(
        skin,
        Vec3::new(6.0 * s, 22.0 * s, 0.0),
        [-2.0 * s, -10.0 * s, -2.0 * s],
        [2.0 * s, 2.0 * s, 2.0 * s],
        (32, 48),
        (4, 12, 4),
    );

    // Braço direito: 4x12x4 px, pivô no ombro (x = -6 px, y = 22 px)
    let arm_right = build_box_part(
        skin,
        Vec3::new(-6.0 * s, 22.0 * s, 0.0),
        [-2.0 * s, -10.0 * s, -2.0 * s],
        [2.0 * s, 2.0 * s, 2.0 * s],
        (40, 16),
        (4, 12, 4),
    );

    // Perna esquerda: 4x12x4 px, pivô no quadril (x = +2 px, y = 12 px)
    let leg_left = build_box_part(
        skin,
        Vec3::new(2.0 * s, 12.0 * s, 0.0),
        [-2.0 * s, -12.0 * s, -2.0 * s],
        [2.0 * s, 0.0, 2.0 * s],
        (16, 48),
        (4, 12, 4),
    );

    // Perna direita: 4x12x4 px, pivô no quadril (x = -2 px, y = 12 px)
    let leg_right = build_box_part(
        skin,
        Vec3::new(-2.0 * s, 12.0 * s, 0.0),
        [-2.0 * s, -12.0 * s, -2.0 * s],
        [2.0 * s, 0.0, 2.0 * s],
        (0, 16),
        (4, 12, 4),
    );

    RiggedModel {
        head,
        body,
        arm_left,
        arm_right,
        leg_left,
        leg_right,
    }
}

fn build_pig_model() -> RiggedModel {
    let s = 1.0 / 16.0;
    let skin = SkinId::Pig;

    // Cabeça + focinho
    let mut head_v = Vec::new();
    let mut head_i = Vec::new();
    push_uv_box(
        &mut head_v,
        &mut head_i,
        skin,
        [-4.0 * s, -4.0 * s, 0.0],
        [4.0 * s, 4.0 * s, 8.0 * s],
        (0, 0),
        (8, 8, 8),
    );
    push_uv_box(
        &mut head_v,
        &mut head_i,
        skin,
        [-2.0 * s, -3.0 * s, 8.0 * s],
        [2.0 * s, 0.0, 9.0 * s],
        (16, 16),
        (4, 3, 1),
    );
    let head = BodyPart {
        pivot: Vec3::new(0.0, 12.0 * s, 6.0 * s),
        mesh: ChunkMesh::from_buffers(&head_v, &head_i),
    };

    // Tronco horizontal (10x8x16 px)
    let body = build_box_part(
        skin,
        Vec3::new(0.0, 10.0 * s, 0.0),
        [-5.0 * s, -4.0 * s, -8.0 * s],
        [5.0 * s, 4.0 * s, 8.0 * s],
        (28, 8),
        (10, 8, 16),
    );

    // 4 patas curtas (4x6x4 px)
    let arm_left = build_box_part(
        skin,
        Vec3::new(3.0 * s, 6.0 * s, 5.0 * s),
        [-2.0 * s, -6.0 * s, -2.0 * s],
        [2.0 * s, 0.0, 2.0 * s],
        (0, 16),
        (4, 6, 4),
    );
    let arm_right = build_box_part(
        skin,
        Vec3::new(-3.0 * s, 6.0 * s, 5.0 * s),
        [-2.0 * s, -6.0 * s, -2.0 * s],
        [2.0 * s, 0.0, 2.0 * s],
        (0, 16),
        (4, 6, 4),
    );
    let leg_left = build_box_part(
        skin,
        Vec3::new(3.0 * s, 6.0 * s, -6.0 * s),
        [-2.0 * s, -6.0 * s, -2.0 * s],
        [2.0 * s, 0.0, 2.0 * s],
        (0, 16),
        (4, 6, 4),
    );
    let leg_right = build_box_part(
        skin,
        Vec3::new(-3.0 * s, 6.0 * s, -6.0 * s),
        [-2.0 * s, -6.0 * s, -2.0 * s],
        [2.0 * s, 0.0, 2.0 * s],
        (0, 16),
        (4, 6, 4),
    );

    RiggedModel {
        head,
        body,
        arm_left,
        arm_right,
        leg_left,
        leg_right,
    }
}

fn build_sheep_model() -> RiggedModel {
    let s = 1.0 / 16.0;
    let skin = SkinId::Sheep;

    let head = build_box_part(
        skin,
        Vec3::new(0.0, 18.0 * s, 6.0 * s),
        [-3.0 * s, -3.0 * s, 0.0],
        [3.0 * s, 3.0 * s, 8.0 * s],
        (0, 0),
        (6, 6, 8),
    );

    // Tronco lanoso (10x10x16 px)
    let body = build_box_part(
        skin,
        Vec3::new(0.0, 17.0 * s, 0.0),
        [-5.0 * s, -5.0 * s, -8.0 * s],
        [5.0 * s, 5.0 * s, 8.0 * s],
        (28, 8),
        (10, 10, 16),
    );

    // 4 patas (4x12x4 px)
    let arm_left = build_box_part(
        skin,
        Vec3::new(3.0 * s, 12.0 * s, 5.0 * s),
        [-2.0 * s, -12.0 * s, -2.0 * s],
        [2.0 * s, 0.0, 2.0 * s],
        (0, 16),
        (4, 12, 4),
    );
    let arm_right = build_box_part(
        skin,
        Vec3::new(-3.0 * s, 12.0 * s, 5.0 * s),
        [-2.0 * s, -12.0 * s, -2.0 * s],
        [2.0 * s, 0.0, 2.0 * s],
        (0, 16),
        (4, 12, 4),
    );
    let leg_left = build_box_part(
        skin,
        Vec3::new(3.0 * s, 12.0 * s, -6.0 * s),
        [-2.0 * s, -12.0 * s, -2.0 * s],
        [2.0 * s, 0.0, 2.0 * s],
        (0, 16),
        (4, 12, 4),
    );
    let leg_right = build_box_part(
        skin,
        Vec3::new(-3.0 * s, 12.0 * s, -6.0 * s),
        [-2.0 * s, -12.0 * s, -2.0 * s],
        [2.0 * s, 0.0, 2.0 * s],
        (0, 16),
        (4, 12, 4),
    );

    RiggedModel {
        head,
        body,
        arm_left,
        arm_right,
        leg_left,
        leg_right,
    }
}

fn build_box_part(
    skin: SkinId,
    pivot: Vec3,
    min: [f32; 3],
    max: [f32; 3],
    uv_origin: (usize, usize),
    box_px: (usize, usize, usize),
) -> BodyPart {
    let mut vertices = Vec::with_capacity(24);
    let mut indices = Vec::with_capacity(36);
    push_uv_box(
        &mut vertices,
        &mut indices,
        skin,
        min,
        max,
        uv_origin,
        box_px,
    );
    BodyPart {
        pivot,
        mesh: ChunkMesh::from_buffers(&vertices, &indices),
    }
}

/// Gera uma caixa 3D mapeada no formato clássico de skin UV (6 faces com layout box-unfold):
/// Layout a partir de `(u0, v0)`:
/// - Top (+Y):    [u0 + d,         v0,     w, d]
/// - Bottom (-Y): [u0 + d + w,     v0,     w, d]
/// - Right (-X):  [u0,             v0 + d, d, h]
/// - Front (+Z):  [u0 + d,         v0 + d, w, h]
/// - Left (+X):   [u0 + d + w,     v0 + d, d, h]
/// - Back (-Z):   [u0 + d + w + d, v0 + d, w, h]
fn push_uv_box(
    vertices: &mut Vec<Vertex>,
    indices: &mut Vec<u32>,
    skin: SkinId,
    min: [f32; 3],
    max: [f32; 3],
    uv_origin: (usize, usize),
    box_px: (usize, usize, usize),
) {
    let (ox, oy) = skin.origin_px();
    let u0 = ox + uv_origin.0;
    let v0 = oy + uv_origin.1;
    let (w, h, d) = box_px;

    let uv_rect = |px: usize, py: usize, pw: usize, ph: usize| -> [[f32; 2]; 4] {
        let inv = 1.0 / (SKIN_ATLAS_SIZE as f32);
        let pad = 0.15 * inv;
        let a_u0 = (px as f32) * inv + pad;
        let a_u1 = ((px + pw) as f32) * inv - pad;
        let a_v0 = (py as f32) * inv + pad;
        let a_v1 = ((py + ph) as f32) * inv - pad;
        // Bottom-left, Bottom-right, Top-right, Top-left (lembrando v0 = topo da textura)
        [[a_u0, a_v1], [a_u1, a_v1], [a_u1, a_v0], [a_u0, a_v0]]
    };

    let faces: [([[f32; 3]; 4], [[f32; 2]; 4], f32); 6] = [
        // +Y Top
        (
            [
                [min[0], max[1], max[2]],
                [max[0], max[1], max[2]],
                [max[0], max[1], min[2]],
                [min[0], max[1], min[2]],
            ],
            uv_rect(u0 + d, v0, w, d),
            1.0,
        ),
        // -Y Bottom
        (
            [
                [min[0], min[1], min[2]],
                [max[0], min[1], min[2]],
                [max[0], min[1], max[2]],
                [min[0], min[1], max[2]],
            ],
            uv_rect(u0 + d + w, v0, w, d),
            0.55,
        ),
        // +X Left
        (
            [
                [max[0], min[1], max[2]],
                [max[0], min[1], min[2]],
                [max[0], max[1], min[2]],
                [max[0], max[1], max[2]],
            ],
            uv_rect(u0 + d + w, v0 + d, d, h),
            0.82,
        ),
        // -X Right
        (
            [
                [min[0], min[1], min[2]],
                [min[0], min[1], max[2]],
                [min[0], max[1], max[2]],
                [min[0], max[1], min[2]],
            ],
            uv_rect(u0, v0 + d, d, h),
            0.82,
        ),
        // +Z Front (frente do personagem)
        (
            [
                [min[0], min[1], max[2]],
                [max[0], min[1], max[2]],
                [max[0], max[1], max[2]],
                [min[0], max[1], max[2]],
            ],
            uv_rect(u0 + d, v0 + d, w, h),
            0.92,
        ),
        // -Z Back
        (
            [
                [max[0], min[1], min[2]],
                [min[0], min[1], min[2]],
                [min[0], max[1], min[2]],
                [max[0], max[1], min[2]],
            ],
            uv_rect(u0 + d + w + d, v0 + d, w, h),
            0.74,
        ),
    ];

    for (corners, uvs, shade) in faces {
        let start = vertices.len() as u32;
        for i in 0..4 {
            vertices.push(Vertex {
                pos: corners[i],
                uv: uvs[i],
                tint: [1.0, 1.0, 1.0],
                light: shade,
            });
        }
        indices.extend_from_slice(&[start, start + 1, start + 2, start + 2, start + 3, start]);
    }
}

/// Calcula a matriz de modelo mundial de um membro articulado a partir do pivô e rotação local.
pub fn part_model_matrix(
    root_pos: Vec3,
    body_yaw_deg: f32,
    scale_y: f32,
    pivot: Vec3,
    rot_x_rad: f32,
    rot_y_rad: f32,
) -> [f32; 16] {
    // Em nosso sistema: yaw = 0 aponta para +X, yaw = -90 aponta para -Z.
    // A malha local tem frente em +Z, então rotacionamos (-yaw + 90) graus em torno de Y.
    let root_rot = Mat4::rotate_y((-body_yaw_deg + 90.0).to_radians());
    let root_trans = Mat4::translate(root_pos.x, root_pos.y, root_pos.z);
    let root_scale = Mat4::scale(1.0, scale_y, 1.0);
    let pivot_trans = Mat4::translate(pivot.x, pivot.y, pivot.z);
    let local_rot = Mat4::rotate_y(rot_y_rad).mul(Mat4::rotate_x(rot_x_rad));

    root_trans
        .mul(root_rot)
        .mul(root_scale)
        .mul(pivot_trans)
        .mul(local_rot)
        .0
}

// --- Pintura procedural das skins 64x64 no atlas 256x256 ---

fn fill_rect(
    pixels: &mut [u8],
    ox: usize,
    oy: usize,
    x: usize,
    y: usize,
    w: usize,
    h: usize,
    c: [u8; 3],
) {
    for dy in 0..h {
        for dx in 0..w {
            let px = ox + x + dx;
            let py = oy + y + dy;
            if px < SKIN_ATLAS_SIZE && py < SKIN_ATLAS_SIZE {
                let idx = (py * SKIN_ATLAS_SIZE + px) * 4;
                pixels[idx] = c[0];
                pixels[idx + 1] = c[1];
                pixels[idx + 2] = c[2];
                pixels[idx + 3] = 255;
            }
        }
    }
}

fn fill_box_uv(
    pixels: &mut [u8],
    ox: usize,
    oy: usize,
    u0: usize,
    v0: usize,
    w: usize,
    h: usize,
    d: usize,
    c: [u8; 3],
) {
    fill_rect(pixels, ox, oy, u0 + d, v0, w, d, c);
    fill_rect(pixels, ox, oy, u0 + d + w, v0, w, d, c);
    fill_rect(pixels, ox, oy, u0, v0 + d, d * 2 + w * 2, h, c);
}

fn paint_skin(pixels: &mut [u8], skin: SkinId) {
    let (ox, oy) = skin.origin_px();
    match skin {
        SkinId::Player => {
            let skin_tone = [214, 168, 128];
            let hair = [62, 40, 24];
            let shirt = [42, 148, 168];
            let pants = [58, 66, 138];
            let shoes = [72, 72, 76];

            // Cabeça (8x8x8 em 0,0)
            fill_box_uv(pixels, ox, oy, 0, 0, 8, 8, 8, skin_tone);
            fill_rect(pixels, ox, oy, 8, 0, 8, 8, hair); // Topo cabelo
            fill_rect(pixels, ox, oy, 0, 8, 32, 2, hair); // Franja/nuca
                                                          // Olhos e boca na face frontal (8..16, 8..16)
            fill_rect(pixels, ox, oy, 9, 11, 2, 1, [245, 245, 245]);
            fill_rect(pixels, ox, oy, 10, 11, 1, 1, [54, 48, 122]);
            fill_rect(pixels, ox, oy, 13, 11, 2, 1, [245, 245, 245]);
            fill_rect(pixels, ox, oy, 13, 11, 1, 1, [54, 48, 122]);
            fill_rect(pixels, ox, oy, 11, 14, 2, 1, [146, 92, 74]);

            // Tronco (8x12x4 em 16,16)
            fill_box_uv(pixels, ox, oy, 16, 16, 8, 12, 4, shirt);
            fill_rect(pixels, ox, oy, 22, 20, 4, 2, skin_tone); // Gola

            // Braços (4x12x4 em 40,16 e 32,48)
            fill_box_uv(pixels, ox, oy, 40, 16, 4, 12, 4, skin_tone);
            fill_rect(pixels, ox, oy, 40, 20, 16, 4, shirt); // Manga
            fill_box_uv(pixels, ox, oy, 32, 48, 4, 12, 4, skin_tone);
            fill_rect(pixels, ox, oy, 32, 52, 16, 4, shirt); // Manga

            // Pernas (4x12x4 em 0,16 e 16,48)
            fill_box_uv(pixels, ox, oy, 0, 16, 4, 12, 4, pants);
            fill_rect(pixels, ox, oy, 0, 30, 16, 2, shoes);
            fill_box_uv(pixels, ox, oy, 16, 48, 4, 12, 4, pants);
            fill_rect(pixels, ox, oy, 16, 62, 16, 2, shoes);
        }
        SkinId::Pig => {
            let pink = [242, 164, 174];
            let snout = [232, 134, 148];
            let nostril = [132, 68, 78];

            fill_box_uv(pixels, ox, oy, 0, 0, 8, 8, 8, pink);
            // Olhos laterais na frente da cabeça (8..16, 8..16)
            fill_rect(pixels, ox, oy, 8, 11, 1, 1, [250, 250, 250]);
            fill_rect(pixels, ox, oy, 9, 11, 1, 1, [30, 30, 34]);
            fill_rect(pixels, ox, oy, 15, 11, 1, 1, [250, 250, 250]);
            fill_rect(pixels, ox, oy, 14, 11, 1, 1, [30, 30, 34]);

            // Focinho (4x3x1 em 16,16)
            fill_box_uv(pixels, ox, oy, 16, 16, 4, 3, 1, snout);
            fill_rect(pixels, ox, oy, 17, 18, 1, 1, nostril);
            fill_rect(pixels, ox, oy, 20, 18, 1, 1, nostril);

            // Tronco (10x8x16 em 28,8) e patas (4x6x4 em 0,16)
            fill_box_uv(pixels, ox, oy, 28, 8, 10, 8, 16, pink);
            fill_box_uv(pixels, ox, oy, 0, 16, 4, 6, 4, [224, 144, 156]);
        }
        SkinId::Sheep => {
            let wool = [238, 238, 242];
            let face = [212, 184, 162];
            let hoof = [118, 102, 92];

            fill_box_uv(pixels, ox, oy, 0, 0, 6, 6, 8, face);
            fill_rect(pixels, ox, oy, 8, 8, 6, 2, wool); // Topo de lã na cabeça
            fill_rect(pixels, ox, oy, 9, 10, 1, 1, [32, 32, 36]);
            fill_rect(pixels, ox, oy, 12, 10, 1, 1, [32, 32, 36]);

            fill_box_uv(pixels, ox, oy, 28, 8, 10, 10, 16, wool);
            fill_box_uv(pixels, ox, oy, 0, 16, 4, 12, 4, face);
            fill_rect(pixels, ox, oy, 0, 30, 16, 2, hoof);
        }
        SkinId::Zombie => {
            let z_skin = [86, 134, 72];
            let z_hair = [42, 68, 36];
            let z_shirt = [44, 124, 132];
            let z_pants = [56, 54, 114];

            fill_box_uv(pixels, ox, oy, 0, 0, 8, 8, 8, z_skin);
            fill_rect(pixels, ox, oy, 8, 0, 8, 8, z_hair);
            fill_rect(pixels, ox, oy, 9, 11, 2, 1, [24, 34, 22]);
            fill_rect(pixels, ox, oy, 13, 11, 2, 1, [24, 34, 22]);

            fill_box_uv(pixels, ox, oy, 16, 16, 8, 12, 4, z_shirt);
            fill_box_uv(pixels, ox, oy, 40, 16, 4, 12, 4, z_skin);
            fill_rect(pixels, ox, oy, 40, 20, 16, 4, z_shirt);
            fill_box_uv(pixels, ox, oy, 32, 48, 4, 12, 4, z_skin);
            fill_rect(pixels, ox, oy, 32, 52, 16, 4, z_shirt);
            fill_box_uv(pixels, ox, oy, 0, 16, 4, 12, 4, z_pants);
            fill_box_uv(pixels, ox, oy, 16, 48, 4, 12, 4, z_pants);
        }
    }
}
