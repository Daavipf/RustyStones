pub const ATLAS_GRID: usize = 8;
pub const TILE_SIZE: usize = 16;
pub const ATLAS_SIZE: usize = ATLAS_GRID * TILE_SIZE; // 128x128

// Índices dos tiles no grid 8x8:
// 0: Branco sólido (entidades/tintura pura)
// 1: Topo de Grama (escala de cinza para tintura de bioma)
// 2: Lateral de Grama (base terra + faixa superior tintável)
// 3: Terra (Dirt)
// 4: Pedra (Stone)
// 5: Pedregulho (Cobblestone)
// 6: Madeira (Wood)
// 7: Vidro (Glass)
// 8: Tábuas de Madeira (Planks)
// 9: Bancada de Trabalho (Crafting Table)

pub struct TextureAtlas {
    pub texture_id: u32,
}

impl TextureAtlas {
    pub fn new() -> Self {
        let mut pixels = vec![255u8; ATLAS_SIZE * ATLAS_SIZE * 4];

        for tile_idx in 0..10 {
            let tx = tile_idx % ATLAS_GRID;
            let ty = tile_idx / ATLAS_GRID;
            for py in 0..TILE_SIZE {
                for px in 0..TILE_SIZE {
                    let rgba = sample_procedural_tile(tile_idx, px, py);
                    let ax = tx * TILE_SIZE + px;
                    let ay = ty * TILE_SIZE + py;
                    let idx = (ay * ATLAS_SIZE + ax) * 4;
                    pixels[idx..idx + 4].copy_from_slice(&rgba);
                }
            }
        }

        let mut texture_id = 0;
        unsafe {
            gl::GenTextures(1, &mut texture_id);
            gl::BindTexture(gl::TEXTURE_2D, texture_id);

            gl::TexImage2D(
                gl::TEXTURE_2D,
                0,
                gl::RGBA8 as i32,
                ATLAS_SIZE as i32,
                ATLAS_SIZE as i32,
                0,
                gl::RGBA,
                gl::UNSIGNED_BYTE,
                pixels.as_ptr() as *const _,
            );

            gl::GenerateMipmap(gl::TEXTURE_2D);
            gl::TexParameteri(
                gl::TEXTURE_2D,
                gl::TEXTURE_MIN_FILTER,
                gl::NEAREST_MIPMAP_LINEAR as i32,
            );
            gl::TexParameteri(gl::TEXTURE_2D, gl::TEXTURE_MAG_FILTER, gl::NEAREST as i32);
            gl::TexParameteri(gl::TEXTURE_2D, gl::TEXTURE_WRAP_S, gl::CLAMP_TO_EDGE as i32);
            gl::TexParameteri(gl::TEXTURE_2D, gl::TEXTURE_WRAP_T, gl::CLAMP_TO_EDGE as i32);
            gl::TexParameteri(gl::TEXTURE_2D, gl::TEXTURE_MAX_LEVEL, 4);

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

    /// Retorna os 4 cantos UV [(u, v); 4] com half-texel inset para evitar bleeding.
    #[inline]
    pub fn tile_uvs(tile_idx: usize) -> [[f32; 2]; 4] {
        let tx = (tile_idx % ATLAS_GRID) as f32;
        let ty = (tile_idx / ATLAS_GRID) as f32;
        let inv = 1.0 / (ATLAS_GRID as f32);
        let pad = 0.25 / (ATLAS_SIZE as f32);

        let u0 = tx * inv + pad;
        let u1 = (tx + 1.0) * inv - pad;
        let v0 = ty * inv + pad;
        let v1 = (ty + 1.0) * inv - pad;

        [[u0, v0], [u1, v0], [u1, v1], [u0, v1]]
    }
}

impl Drop for TextureAtlas {
    fn drop(&mut self) {
        unsafe {
            gl::DeleteTextures(1, &self.texture_id);
        }
    }
}

#[inline]
fn hash2d(x: usize, y: usize, seed: u32) -> u32 {
    let mut h = (x as u32).wrapping_mul(374761393)
        ^ (y as u32).wrapping_mul(668265263)
        ^ seed.wrapping_mul(1442695041);
    h = (h ^ (h >> 13)).wrapping_mul(1274126177);
    h ^ (h >> 16)
}

fn sample_procedural_tile(tile: usize, x: usize, y: usize) -> [u8; 4] {
    let n = (hash2d(x, y, tile as u32) & 0xFF) as i32;
    let delta = (n % 28) - 14;

    let clamp_u8 = |v: i32| v.clamp(0, 255) as u8;

    match tile {
        // 0: Branco neutro
        0 => [255, 255, 255, 255],
        // 1: Topo da grama (escala de cinza luminosa para multiplicar pela tintura de bioma)
        1 => {
            let v = clamp_u8(218 + delta);
            [v, v, v, 255]
        }
        // 2: Lateral da grama (parte superior y >= 11 em cinza tintável; base em terra)
        2 => {
            let overhang = 11 - ((hash2d(x, 0, 99) % 3) as usize);
            if y >= overhang {
                let v = clamp_u8(215 + delta);
                [v, v, v, 255]
            } else {
                sample_procedural_tile(3, x, y)
            }
        }
        // 3: Terra (Dirt)
        3 => {
            let pebble = if (hash2d(x, y, 31) & 15) == 0 { -22 } else { 0 };
            [
                clamp_u8(134 + delta + pebble),
                clamp_u8(94 + delta + pebble),
                clamp_u8(62 + delta + pebble),
                255,
            ]
        }
        // 4: Pedra (Stone)
        4 => {
            let band = ((hash2d(x / 2, y, 47) & 0x1F) as i32) - 16;
            let base = 128 + (delta / 2) + band;
            [clamp_u8(base), clamp_u8(base + 2), clamp_u8(base + 5), 255]
        }
        // 5: Pedregulho (Cobblestone)
        5 => {
            let cell = hash2d(x / 4, y / 4, 53);
            let border = x % 4 == 0 || y % 4 == 0;
            let shade = if border {
                -34
            } else {
                ((cell & 0x1F) as i32) - 12
            };
            let base = 112 + shade + (delta / 3);
            [clamp_u8(base), clamp_u8(base), clamp_u8(base + 3), 255]
        }
        // 6: Madeira (Wood)
        6 => {
            let grain = ((hash2d(x, y / 3, 61) & 0x1F) as i32) - 15;
            [
                clamp_u8(162 + grain + delta / 3),
                clamp_u8(122 + grain + delta / 3),
                clamp_u8(74 + grain / 2),
                255,
            ]
        }
        // 7: Vidro (Glass)
        7 => {
            let is_frame = x == 0 || x == 15 || y == 0 || y == 15;
            let is_glint = (x == 3 && y == 12) || (x == 4 && y == 11) || (x == 12 && y == 4);
            if is_frame {
                [215, 238, 245, 255]
            } else if is_glint {
                [245, 252, 255, 210]
            } else {
                [185, 225, 238, 64]
            }
        }
        // 8: Tábuas de Madeira (Planks)
        8 => {
            let plank_seam =
                y % 4 == 0 || (x == 8 && (y / 4) % 2 == 0) || (x == 0 && (y / 4) % 2 == 1);
            let shade = if plank_seam { -32 } else { delta / 3 };
            [
                clamp_u8(194 + shade),
                clamp_u8(152 + shade),
                clamp_u8(94 + shade),
                255,
            ]
        }
        // 9: Bancada de Trabalho (Crafting Table - grade 3x3 embutida)
        9 => {
            let is_border = x <= 1 || x >= 14 || y <= 1 || y >= 14;
            let is_grid = !is_border && ((x - 2) % 4 == 0 || (y - 2) % 4 == 0);
            if is_border {
                [
                    clamp_u8(116 + delta / 3),
                    clamp_u8(78 + delta / 3),
                    clamp_u8(44 + delta / 3),
                    255,
                ]
            } else if is_grid {
                [72, 46, 26, 255]
            } else {
                [
                    clamp_u8(186 + delta / 3),
                    clamp_u8(144 + delta / 3),
                    clamp_u8(88 + delta / 3),
                    255,
                ]
            }
        }
        _ => [255, 0, 255, 255],
    }
}
