use image::{ImageBuffer, Rgba, RgbaImage};

use super::TILE_SIZE;

pub(crate) fn generate_fallback_tile(name: &str) -> RgbaImage {
    let mut img: RgbaImage = ImageBuffer::new(TILE_SIZE, TILE_SIZE);
    for y in 0..TILE_SIZE {
        for x in 0..TILE_SIZE {
            let hash = ((x.wrapping_mul(374761393) ^ y.wrapping_mul(668265263)) >> 13) & 0xFF;
            let grain = (hash as i32 % 24) - 12;

            if name == "leaves" {
                // Padrão orgânico com ~25% de frestas transparentes entre clusters de folhas
                let cluster = ((x / 2).wrapping_mul(73) ^ (y / 2).wrapping_mul(151) ^ hash) & 0x0F;
                if cluster < 4 {
                    img.put_pixel(x, y, Rgba([0, 0, 0, 0]));
                    continue;
                }
            }

            if name == "grass_side_overlay" {
                let grass_edge = 3 + ((x * 7) % 3);
                if y >= grass_edge {
                    img.put_pixel(x, y, Rgba([0, 0, 0, 0]));
                    continue;
                }
                let shade = (212 + grain).clamp(0, 255) as u8;
                img.put_pixel(x, y, Rgba([shade, shade, shade, 255]));
                continue;
            }

            let rgb = match name {
                "grass_top" => [214, 214, 214], // Escala de cinza para multiplicação por tint_color
                "grass_side" => [122, 82, 48], // Base de terra (a grama vem pelo grass_side_overlay)
                // ... dirt, stone, sand, wood_side, wood_top mantidos iguais ...
                "leaves" => {
                    if (x + y) % 3 == 0 {
                        [184, 184, 184]
                    } else {
                        [218, 218, 218]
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
                "crafting_table_top" => {
                    let is_border = x == 0 || x == 15 || y == 0 || y == 15;
                    let is_grid = (2..=13).contains(&x)
                        && (2..=13).contains(&y)
                        && (x == 5 || x == 10 || y == 5 || y == 10);
                    if is_border {
                        [96, 62, 30]
                    } else if is_grid {
                        [74, 46, 20]
                    } else {
                        [182, 140, 84]
                    }
                }
                "crafting_table_side" => {
                    let is_edge = x == 0 || x == 15;
                    if y < 4 {
                        if is_edge {
                            [74, 46, 20]
                        } else {
                            [114, 74, 38]
                        }
                    } else if is_edge || y == 15 {
                        [88, 56, 26]
                    } else if (x == 4 || x == 11) && (6..=12).contains(&y) {
                        [152, 156, 164]
                    } else if x % 4 == 0 {
                        [124, 82, 42]
                    } else {
                        [148, 102, 54]
                    }
                }
                "crafting_table_front" => {
                    let is_edge = x == 0 || x == 15;
                    if y < 4 {
                        if is_edge {
                            [74, 46, 20]
                        } else {
                            [114, 74, 38]
                        }
                    } else if is_edge || y == 15 || x == 7 || x == 8 {
                        [88, 56, 26]
                    } else if (3..=5).contains(&x) && (6..=11).contains(&y) {
                        [56, 36, 18]
                    } else if (10..=12).contains(&x) && (6..=11).contains(&y) {
                        [186, 174, 150]
                    } else {
                        [148, 102, 54]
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
