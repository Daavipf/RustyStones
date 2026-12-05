use image::{ImageBuffer, Rgba, RgbaImage};

use super::TILE_SIZE;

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

pub(crate) fn generate_ui_fallback_tile(name: &str) -> RgbaImage {
    let mut img: RgbaImage = ImageBuffer::from_pixel(TILE_SIZE, TILE_SIZE, Rgba([0, 0, 0, 0]));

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
