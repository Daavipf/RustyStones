use image::{ImageBuffer, Rgba, RgbaImage};

use super::TILE_SIZE;

pub(crate) fn generate_fallback_tile(name: &str) -> RgbaImage {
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
