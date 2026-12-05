/*use std::collections::HashMap;
use std::fs;
use std::path::Path;

use glow::HasContext;
use image::{ImageBuffer, Rgba, RgbaImage};

use crate::domain::block::BlockId;
use crate::domain::texture_atlas::{BlockFace, TextureUvProvider, UvRect};

const TILE_SIZE: u32 = 16;
const ATLAS_GRID: u32 = 8; // 8x8 tiles = 128x128 px (suporta até 64 texturas de bloco)
const ATLAS_SIZE: u32 = TILE_SIZE * ATLAS_GRID;

pub struct TextureAtlas {
    pub texture: glow::Texture,
    uvs: HashMap<(BlockId, BlockFace), UvRect>,
}

impl TextureUvProvider for TextureAtlas {
    #[inline]
    fn get_uv(&self, block: BlockId, face: BlockFace) -> UvRect {
        self.uvs.get(&(block, face)).copied().unwrap_or(UvRect {
            u_min: 0.0,
            v_min: 0.0,
            u_max: 1.0 / ATLAS_GRID as f32,
            v_max: 1.0 / ATLAS_GRID as f32,
        })
    }
}

pub struct AtlasBuilder {
    tiles: Vec<(String, RgbaImage)>,
    tile_indices: HashMap<String, u32>,
    mappings: HashMap<(BlockId, BlockFace), String>,
}

impl AtlasBuilder {
    pub fn new() -> Self {
        Self {
            tiles: Vec::new(),
            tile_indices: HashMap::new(),
            mappings: HashMap::new(),
        }
    }

    /// Registra uma textura 16x16 de `assets/textures/blocks/<name>.png` (ou cria fallback procedural)
    pub fn register_tile(&mut self, name: &str, base_dir: &Path) {
        if self.tile_indices.contains_key(name) {
            return;
        }
        let path = base_dir.join(format!("{}.png", name));
        let img = if path.exists() {
            image::open(&path)
                .map(|i| {
                    image::imageops::resize(
                        &i.to_rgba8(),
                        TILE_SIZE,
                        TILE_SIZE,
                        image::imageops::FilterType::Nearest,
                    )
                })
                .unwrap_or_else(|_| Self::generate_fallback_tile(name))
        } else {
            let fallback = Self::generate_fallback_tile(name);
            let _ = fs::create_dir_all(base_dir);
            let _ = fallback.save(&path); // Salva template .png para fácil edição externa
            fallback
        };

        let idx = self.tiles.len() as u32;
        self.tile_indices.insert(name.to_string(), idx);
        self.tiles.push((name.to_string(), img));
    }

    pub fn map_all_faces(&mut self, block: BlockId, tile_name: &str) {
        for face in [
            BlockFace::Top,
            BlockFace::Bottom,
            BlockFace::North,
            BlockFace::South,
            BlockFace::West,
            BlockFace::East,
        ] {
            self.mappings.insert((block, face), tile_name.to_string());
        }
    }

    pub fn map_face(&mut self, block: BlockId, face: BlockFace, tile_name: &str) {
        self.mappings.insert((block, face), tile_name.to_string());
    }

    /// Constrói o Texture Atlas com mipmaps manuais por tile (evita texture bleeding)
    pub unsafe fn build(self, gl: &glow::Context) -> Result<TextureAtlas, String> {
        let mut uvs = HashMap::new();
        let inv_grid = 1.0 / ATLAS_GRID as f32;
        // Pequeno inset de 0.001 evita sangramento de borda em ponto flutuante
        let eps = 0.0005;

        for ((block, face), tile_name) in &self.mappings {
            if let Some(&idx) = self.tile_indices.get(tile_name) {
                let gx = (idx % ATLAS_GRID) as f32;
                let gy = (idx / ATLAS_GRID) as f32;
                uvs.insert(
                    (*block, *face),
                    UvRect {
                        u_min: gx * inv_grid + eps,
                        v_min: gy * inv_grid + eps,
                        u_max: (gx + 1.0) * inv_grid - eps,
                        v_max: (gy + 1.0) * inv_grid - eps,
                    },
                );
            }
        }

        let texture = gl.create_texture()?;
        gl.bind_texture(glow::TEXTURE_2D, Some(texture));
        gl.tex_parameter_i32(
            glow::TEXTURE_2D,
            glow::TEXTURE_MIN_FILTER,
            glow::NEAREST_MIPMAP_LINEAR as i32,
        );
        gl.tex_parameter_i32(
            glow::TEXTURE_2D,
            glow::TEXTURE_MAG_FILTER,
            glow::NEAREST as i32,
        );
        gl.tex_parameter_i32(
            glow::TEXTURE_2D,
            glow::TEXTURE_WRAP_S,
            glow::CLAMP_TO_EDGE as i32,
        );
        gl.tex_parameter_i32(
            glow::TEXTURE_2D,
            glow::TEXTURE_WRAP_T,
            glow::CLAMP_TO_EDGE as i32,
        );

        // Gera 5 níveis de mipmap manuais (16x16 -> 8x8 -> 4x4 -> 2x2 -> 1x1 por tile)
        let max_level = 4i32;
        gl.tex_parameter_i32(glow::TEXTURE_2D, glow::TEXTURE_MAX_LEVEL, max_level);

        let mut current_tiles: Vec<RgbaImage> =
            self.tiles.into_iter().map(|(_, img)| img).collect();

        for level in 0..=max_level {
            let tile_dim = TILE_SIZE >> level;
            let atlas_dim = ATLAS_SIZE >> level;
            let mut atlas_img: RgbaImage = ImageBuffer::new(atlas_dim, atlas_dim);

            for (idx, tile) in current_tiles.iter().enumerate() {
                let gx = (idx as u32 % ATLAS_GRID) * tile_dim;
                let gy = (idx as u32 / ATLAS_GRID) * tile_dim;
                image::imageops::replace(&mut atlas_img, tile, gx as i64, gy as i64);
            }

            gl.tex_image_2d(
                glow::TEXTURE_2D,
                level,
                glow::RGBA as i32,
                atlas_dim as i32,
                atlas_dim as i32,
                0,
                glow::RGBA,
                glow::UNSIGNED_BYTE,
                Some(atlas_img.as_raw()),
            );

            if level < max_level {
                current_tiles = current_tiles
                    .into_iter()
                    .map(|img| downsample_box_2x2(&img))
                    .collect();
            }
        }

        gl.bind_texture(glow::TEXTURE_2D, None);
        Ok(TextureAtlas { texture, uvs })
    }

    fn generate_fallback_tile(name: &str) -> RgbaImage {
        let mut img: RgbaImage = ImageBuffer::new(TILE_SIZE, TILE_SIZE);
        for y in 0..TILE_SIZE {
            for x in 0..TILE_SIZE {
                let hash = ((x.wrapping_mul(374761393) ^ y.wrapping_mul(668265263)) >> 13) & 0xFF;
                let grain = (hash as i32 % 24) - 12;

                let rgb = match name {
                    "grass_top" => [62, 166, 56],
                    "grass_side" => {
                        let grass_edge = 3 + ((x * 7) % 3);
                        if y < grass_edge {
                            [62, 166, 56]
                        } else {
                            [122, 82, 48]
                        }
                    }
                    "dirt" => [122, 82, 48],
                    "stone" => [118, 118, 124],
                    "sand" => [222, 210, 144],
                    "wood_side" => {
                        if x % 4 == 0 {
                            [84, 54, 26]
                        } else {
                            [106, 70, 36]
                        }
                    }
                    "wood_top" => {
                        let dx = (x as i32 - 8).abs();
                        let dy = (y as i32 - 8).abs();
                        let ring = dx.max(dy);
                        if ring == 7 {
                            [84, 54, 26]
                        } else if ring % 2 == 0 {
                            [184, 148, 92]
                        } else {
                            [156, 120, 70]
                        }
                    }
                    "leaves" => {
                        if (x + y) % 3 == 0 {
                            [34, 116, 36]
                        } else {
                            [48, 142, 46]
                        }
                    }
                    "cactus_side" => {
                        if x % 4 == 0 {
                            [24, 112, 38]
                        } else if (x + y * 3) % 11 == 0 {
                            [210, 224, 180] // Espinhos claros
                        } else {
                            [38, 148, 56]
                        }
                    }
                    "cactus_top" => {
                        let edge = x == 0 || x == 15 || y == 0 || y == 15;
                        if edge {
                            [24, 112, 38]
                        } else {
                            [72, 176, 82]
                        }
                    }
                    "bedrock" => {
                        if hash > 140 {
                            [32, 32, 36]
                        } else {
                            [64, 64, 70]
                        }
                    }
                    _ => [200, 0, 200],
                };

                let r = (rgb[0] + grain).clamp(0, 255) as u8;
                let g = (rgb[1] + grain).clamp(0, 255) as u8;
                let b = (rgb[2] + grain).clamp(0, 255) as u8;
                img.put_pixel(x, y, Rgba([r, g, b, 255]));
            }
        }
        img
    }
}

fn downsample_box_2x2(src: &RgbaImage) -> RgbaImage {
    let nw = (src.width() / 2).max(1);
    let nh = (src.height() / 2).max(1);
    let mut dst: RgbaImage = ImageBuffer::new(nw, nh);

    for y in 0..nh {
        for x in 0..nw {
            let p00 = src.get_pixel(x * 2, y * 2).0;
            let p10 = src.get_pixel((x * 2 + 1).min(src.width() - 1), y * 2).0;
            let p01 = src.get_pixel(x * 2, (y * 2 + 1).min(src.height() - 1)).0;
            let p11 = src
                .get_pixel(
                    (x * 2 + 1).min(src.width() - 1),
                    (y * 2 + 1).min(src.height() - 1),
                )
                .0;

            let mut avg = [0u8; 4];
            for c in 0..4 {
                avg[c] =
                    ((p00[c] as u32 + p10[c] as u32 + p01[c] as u32 + p11[c] as u32) / 4) as u8;
            }
            dst.put_pixel(x, y, Rgba(avg));
        }
    }
    dst
}

/// Carrega `assets/textures/font.png` (grade ASCII 16x8 de glifos 8x8) ou gera fonte bitmap nítida
pub unsafe fn load_bitmap_font(gl: &glow::Context, path: &Path) -> Result<glow::Texture, String> {
    let img: RgbaImage = if path.exists() {
        image::open(path)
            .map(|i| i.to_rgba8())
            .unwrap_or_else(|_| generate_builtin_font())
    } else {
        let generated = generate_builtin_font();
        if let Some(parent) = path.parent() {
            let _ = fs::create_dir_all(parent);
        }
        let _ = generated.save(path); // Salva font.png padrão editável
        generated
    };

    let tex = gl.create_texture()?;
    gl.bind_texture(glow::TEXTURE_2D, Some(tex));
    gl.tex_parameter_i32(
        glow::TEXTURE_2D,
        glow::TEXTURE_MIN_FILTER,
        glow::NEAREST as i32,
    );
    gl.tex_parameter_i32(
        glow::TEXTURE_2D,
        glow::TEXTURE_MAG_FILTER,
        glow::NEAREST as i32,
    );
    gl.tex_parameter_i32(
        glow::TEXTURE_2D,
        glow::TEXTURE_WRAP_S,
        glow::CLAMP_TO_EDGE as i32,
    );
    gl.tex_parameter_i32(
        glow::TEXTURE_2D,
        glow::TEXTURE_WRAP_T,
        glow::CLAMP_TO_EDGE as i32,
    );

    gl.tex_image_2d(
        glow::TEXTURE_2D,
        0,
        glow::RGBA as i32,
        img.width() as i32,
        img.height() as i32,
        0,
        glow::RGBA,
        glow::UNSIGNED_BYTE,
        Some(img.as_raw()),
    );
    gl.bind_texture(glow::TEXTURE_2D, None);
    Ok(tex)
}

/// Gera uma textura 128x64 (16 colunas x 8 linhas = ASCII 0..127, glifos 8x8)
fn generate_builtin_font() -> RgbaImage {
    let mut img: RgbaImage = ImageBuffer::from_pixel(128, 64, Rgba([0, 0, 0, 0]));
    for ch in 32u8..127u8 {
        let gx = (ch % 16) as u32 * 8;
        let gy = (ch / 16) as u32 * 8;
        let rows = glyph_8x8(ch as char);
        for (ry, row_bits) in rows.iter().enumerate() {
            for rx in 0..8 {
                if (row_bits >> (7 - rx)) & 1 == 1 {
                    img.put_pixel(gx + rx, gy + ry as u32, Rgba([255, 255, 255, 255]));
                }
            }
        }
    }
    img
}

fn glyph_8x8(c: char) -> [u8; 8] {
    match c.to_ascii_uppercase() {
        '0' => [0x3C, 0x66, 0x6E, 0x76, 0x66, 0x66, 0x3C, 0x00],
        '1' => [0x18, 0x38, 0x18, 0x18, 0x18, 0x18, 0x7E, 0x00],
        '2' => [0x3C, 0x66, 0x06, 0x1C, 0x30, 0x66, 0x7E, 0x00],
        '3' => [0x3C, 0x66, 0x06, 0x1C, 0x06, 0x66, 0x3C, 0x00],
        '4' => [0x0E, 0x1E, 0x36, 0x66, 0x7F, 0x06, 0x06, 0x00],
        '5' => [0x7E, 0x60, 0x7C, 0x06, 0x06, 0x66, 0x3C, 0x00],
        '6' => [0x1C, 0x30, 0x60, 0x7C, 0x66, 0x66, 0x3C, 0x00],
        '7' => [0x7E, 0x66, 0x0C, 0x18, 0x18, 0x18, 0x18, 0x00],
        '8' => [0x3C, 0x66, 0x66, 0x3C, 0x66, 0x66, 0x3C, 0x00],
        '9' => [0x3C, 0x66, 0x66, 0x3E, 0x06, 0x0C, 0x38, 0x00],
        'A' => [0x18, 0x3C, 0x66, 0x66, 0x7E, 0x66, 0x66, 0x00],
        'B' => [0x7C, 0x66, 0x66, 0x7C, 0x66, 0x66, 0x7C, 0x00],
        'C' => [0x3C, 0x66, 0x60, 0x60, 0x60, 0x66, 0x3C, 0x00],
        'D' => [0x78, 0x6C, 0x66, 0x66, 0x66, 0x6C, 0x78, 0x00],
        'E' => [0x7E, 0x60, 0x60, 0x78, 0x60, 0x60, 0x7E, 0x00],
        'F' => [0x7E, 0x60, 0x60, 0x78, 0x60, 0x60, 0x60, 0x00],
        'G' => [0x3C, 0x66, 0x60, 0x6E, 0x66, 0x66, 0x3E, 0x00],
        'H' => [0x66, 0x66, 0x66, 0x7E, 0x66, 0x66, 0x66, 0x00],
        'I' => [0x3C, 0x18, 0x18, 0x18, 0x18, 0x18, 0x3C, 0x00],
        'J' => [0x1E, 0x0C, 0x0C, 0x0C, 0x6C, 0x6C, 0x38, 0x00],
        'K' => [0x66, 0x6C, 0x78, 0x70, 0x78, 0x6C, 0x66, 0x00],
        'L' => [0x60, 0x60, 0x60, 0x60, 0x60, 0x60, 0x7E, 0x00],
        'M' => [0x63, 0x77, 0x7F, 0x6B, 0x63, 0x63, 0x63, 0x00],
        'N' => [0x66, 0x76, 0x7E, 0x7E, 0x6E, 0x66, 0x66, 0x00],
        'O' => [0x3C, 0x66, 0x66, 0x66, 0x66, 0x66, 0x3C, 0x00],
        'P' => [0x7C, 0x66, 0x66, 0x7C, 0x60, 0x60, 0x60, 0x00],
        'Q' => [0x3C, 0x66, 0x66, 0x66, 0x6A, 0x6C, 0x36, 0x00],
        'R' => [0x7C, 0x66, 0x66, 0x7C, 0x6C, 0x66, 0x66, 0x00],
        'S' => [0x3C, 0x66, 0x60, 0x3C, 0x06, 0x66, 0x3C, 0x00],
        'T' => [0x7E, 0x18, 0x18, 0x18, 0x18, 0x18, 0x18, 0x00],
        'U' => [0x66, 0x66, 0x66, 0x66, 0x66, 0x66, 0x3C, 0x00],
        'V' => [0x66, 0x66, 0x66, 0x66, 0x66, 0x3C, 0x18, 0x00],
        'W' => [0x63, 0x63, 0x63, 0x6B, 0x7F, 0x77, 0x63, 0x00],
        'X' => [0x66, 0x66, 0x3C, 0x18, 0x3C, 0x66, 0x66, 0x00],
        'Y' => [0x66, 0x66, 0x66, 0x3C, 0x18, 0x18, 0x18, 0x00],
        'Z' => [0x7E, 0x06, 0x0C, 0x18, 0x30, 0x60, 0x7E, 0x00],
        ':' => [0x00, 0x18, 0x18, 0x00, 0x18, 0x18, 0x00, 0x00],
        '.' => [0x00, 0x00, 0x00, 0x00, 0x00, 0x18, 0x18, 0x00],
        ',' => [0x00, 0x00, 0x00, 0x00, 0x00, 0x18, 0x18, 0x30],
        '-' => [0x00, 0x00, 0x00, 0x7E, 0x00, 0x00, 0x00, 0x00],
        '+' => [0x00, 0x18, 0x18, 0x7E, 0x18, 0x18, 0x00, 0x00],
        '/' => [0x06, 0x0C, 0x18, 0x30, 0x60, 0x40, 0x00, 0x00],
        '(' => [0x0C, 0x18, 0x30, 0x30, 0x30, 0x18, 0x0C, 0x00],
        ')' => [0x30, 0x18, 0x0C, 0x0C, 0x0C, 0x18, 0x30, 0x00],
        '[' => [0x3C, 0x30, 0x30, 0x30, 0x30, 0x30, 0x3C, 0x00],
        ']' => [0x3C, 0x0C, 0x0C, 0x0C, 0x0C, 0x0C, 0x3C, 0x00],
        '|' => [0x18, 0x18, 0x18, 0x18, 0x18, 0x18, 0x18, 0x00],
        '_' => [0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x7E, 0x00],
        '!' => [0x18, 0x18, 0x18, 0x18, 0x18, 0x00, 0x18, 0x00],
        _ => [0x00; 8],
    }
}

/// Atlas dedicado para ícones de HUD (corações, pernis de fome) e itens (maçã, carne)
pub struct UiAtlas {
    pub texture: glow::Texture,
    uvs: HashMap<String, UvRect>,
}

impl UiAtlas {
    pub unsafe fn load(gl: &glow::Context, ui_dir: &Path) -> Result<Self, String> {
        let _ = fs::create_dir_all(ui_dir);
        let names = [
            "heart_full",
            "heart_half",
            "heart_empty",
            "hunger_full",
            "hunger_half",
            "hunger_empty",
            "apple",
            "cooked_beef",
        ];

        // Grade 4x4 de tiles 16x16 = 64x64 px
        let grid = 4u32;
        let tile_sz = 16u32;
        let atlas_sz = grid * tile_sz;
        let mut atlas_img: RgbaImage =
            ImageBuffer::from_pixel(atlas_sz, atlas_sz, Rgba([0, 0, 0, 0]));
        let mut uvs = HashMap::new();
        let inv_grid = 1.0 / grid as f32;
        let eps = 0.001;

        for (idx, name) in names.iter().enumerate() {
            let path = ui_dir.join(format!("{}.png", name));
            let img = if path.exists() {
                image::open(&path)
                    .map(|i| {
                        image::imageops::resize(
                            &i.to_rgba8(),
                            tile_sz,
                            tile_sz,
                            image::imageops::FilterType::Nearest,
                        )
                    })
                    .unwrap_or_else(|_| generate_ui_fallback_tile(name))
            } else {
                let fallback = generate_ui_fallback_tile(name);
                let _ = fallback.save(&path);
                fallback
            };

            let gx = (idx as u32) % grid;
            let gy = (idx as u32) / grid;
            image::imageops::replace(
                &mut atlas_img,
                &img,
                (gx * tile_sz) as i64,
                (gy * tile_sz) as i64,
            );

            uvs.insert(
                name.to_string(),
                UvRect {
                    u_min: gx as f32 * inv_grid + eps,
                    v_min: gy as f32 * inv_grid + eps,
                    u_max: (gx + 1) as f32 * inv_grid - eps,
                    v_max: (gy + 1) as f32 * inv_grid - eps,
                },
            );
        }

        let texture = gl.create_texture()?;
        gl.bind_texture(glow::TEXTURE_2D, Some(texture));
        gl.tex_parameter_i32(
            glow::TEXTURE_2D,
            glow::TEXTURE_MIN_FILTER,
            glow::NEAREST as i32,
        );
        gl.tex_parameter_i32(
            glow::TEXTURE_2D,
            glow::TEXTURE_MAG_FILTER,
            glow::NEAREST as i32,
        );
        gl.tex_parameter_i32(
            glow::TEXTURE_2D,
            glow::TEXTURE_WRAP_S,
            glow::CLAMP_TO_EDGE as i32,
        );
        gl.tex_parameter_i32(
            glow::TEXTURE_2D,
            glow::TEXTURE_WRAP_T,
            glow::CLAMP_TO_EDGE as i32,
        );
        gl.tex_image_2d(
            glow::TEXTURE_2D,
            0,
            glow::RGBA as i32,
            atlas_sz as i32,
            atlas_sz as i32,
            0,
            glow::RGBA,
            glow::UNSIGNED_BYTE,
            Some(atlas_img.as_raw()),
        );
        gl.bind_texture(glow::TEXTURE_2D, None);

        Ok(Self { texture, uvs })
    }

    #[inline]
    pub fn get(&self, name: &str) -> UvRect {
        self.uvs.get(name).copied().unwrap_or_default()
    }
}

fn generate_ui_fallback_tile(name: &str) -> RgbaImage {
    let mut img: RgbaImage = ImageBuffer::from_pixel(16, 16, Rgba([0, 0, 0, 0]));

    // Máscara 16x16 de coração pixel-art (0 = vazio, 1 = borda preta, 2 = preenchimento, 3 = brilho)
    const HEART_MASK: [[u8; 16]; 16] = [
        [0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0],
        [0, 0, 1, 1, 1, 0, 0, 0, 0, 0, 1, 1, 1, 0, 0, 0],
        [0, 1, 2, 2, 2, 1, 0, 0, 0, 1, 2, 2, 2, 1, 0, 0],
        [1, 2, 3, 3, 2, 2, 1, 0, 1, 2, 2, 2, 2, 2, 1, 0],
        [1, 2, 3, 2, 2, 2, 2, 1, 2, 2, 2, 2, 2, 2, 1, 0],
        [1, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 1, 0],
        [1, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 1, 0],
        [0, 1, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 1, 0, 0],
        [0, 0, 1, 2, 2, 2, 2, 2, 2, 2, 2, 2, 1, 0, 0, 0],
        [0, 0, 0, 1, 2, 2, 2, 2, 2, 2, 2, 1, 0, 0, 0, 0],
        [0, 0, 0, 0, 1, 2, 2, 2, 2, 2, 1, 0, 0, 0, 0, 0],
        [0, 0, 0, 0, 0, 1, 2, 2, 2, 1, 0, 0, 0, 0, 0, 0],
        [0, 0, 0, 0, 0, 0, 1, 2, 1, 0, 0, 0, 0, 0, 0, 0],
        [0, 0, 0, 0, 0, 0, 0, 1, 0, 0, 0, 0, 0, 0, 0, 0],
        [0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0],
        [0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0],
    ];

    // Máscara 16x16 de pernil (coxa de carne)
    const HUNGER_MASK: [[u8; 16]; 16] = [
        [0, 0, 0, 0, 0, 0, 0, 0, 1, 1, 1, 1, 0, 0, 0, 0],
        [0, 0, 0, 0, 0, 0, 0, 1, 2, 2, 2, 2, 1, 0, 0, 0],
        [0, 0, 0, 0, 0, 0, 1, 2, 3, 2, 2, 2, 2, 1, 0, 0],
        [0, 0, 0, 0, 0, 0, 1, 2, 2, 2, 2, 2, 2, 1, 0, 0],
        [0, 0, 0, 0, 0, 0, 1, 2, 2, 2, 2, 2, 2, 1, 0, 0],
        [0, 0, 0, 0, 0, 1, 2, 2, 2, 2, 2, 2, 1, 0, 0, 0],
        [0, 0, 0, 0, 1, 2, 2, 2, 2, 2, 1, 1, 0, 0, 0, 0],
        [0, 0, 0, 1, 3, 3, 2, 1, 1, 1, 0, 0, 0, 0, 0, 0],
        [0, 0, 1, 3, 3, 1, 1, 0, 0, 0, 0, 0, 0, 0, 0, 0],
        [0, 1, 3, 3, 1, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0],
        [0, 1, 1, 1, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0],
        [0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0],
        [0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0],
        [0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0],
        [0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0],
        [0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0],
    ];

    match name {
        "heart_full" | "heart_half" | "heart_empty" => {
            for y in 0..16 {
                for x in 0..16 {
                    let v = HEART_MASK[y][x];
                    let color = match v {
                        1 => Rgba([20, 12, 16, 255]),
                        2 | 3 => {
                            let filled = match name {
                                "heart_full" => true,
                                "heart_half" => x < 8,
                                _ => false,
                            };
                            if filled {
                                if v == 3 {
                                    Rgba([255, 160, 160, 255])
                                } else {
                                    Rgba([224, 32, 42, 255])
                                }
                            } else {
                                Rgba([48, 36, 40, 210])
                            }
                        }
                        _ => Rgba([0, 0, 0, 0]),
                    };
                    img.put_pixel(x as u32, y as u32, color);
                }
            }
        }
        "hunger_full" | "hunger_half" | "hunger_empty" => {
            for y in 0..16 {
                for x in 0..16 {
                    let v = HUNGER_MASK[y][x];
                    let color = match v {
                        1 => Rgba([32, 20, 12, 255]),
                        2 => {
                            let filled = match name {
                                "hunger_full" => true,
                                "hunger_half" => x >= 8,
                                _ => false,
                            };
                            if filled {
                                Rgba([188, 108, 48, 255])
                            } else {
                                Rgba([52, 40, 32, 210])
                            }
                        }
                        3 => Rgba([235, 225, 205, 255]), // Osso
                        _ => Rgba([0, 0, 0, 0]),
                    };
                    img.put_pixel(x as u32, y as u32, color);
                }
            }
        }
        "apple" => {
            for y in 3..14 {
                for x in 3..13 {
                    let dx = x as i32 - 8;
                    let dy = y as i32 - 8;
                    if dx * dx + dy * dy <= 22 {
                        let c = if dx < -1 && dy < -1 {
                            Rgba([255, 130, 130, 255])
                        } else {
                            Rgba([215, 28, 36, 255])
                        };
                        img.put_pixel(x, y, c);
                    }
                }
            }
            img.put_pixel(8, 2, Rgba([110, 70, 30, 255]));
            img.put_pixel(9, 2, Rgba([60, 175, 50, 255]));
            img.put_pixel(10, 2, Rgba([60, 175, 50, 255]));
        }
        "cooked_beef" => {
            for y in 4..13 {
                for x in 2..14 {
                    let dx = (x as i32 - 8) as f32 / 5.5;
                    let dy = (y as i32 - 8) as f32 / 3.8;
                    if dx * dx + dy * dy <= 1.0 {
                        let c = if (x + y) % 4 == 0 {
                            Rgba([95, 50, 26, 255])
                        } else {
                            Rgba([148, 82, 44, 255])
                        };
                        img.put_pixel(x, y, c);
                    }
                }
            }
        }
        _ => {}
    }

    img
}
*/
