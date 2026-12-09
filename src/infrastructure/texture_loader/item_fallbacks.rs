use image::{ImageBuffer, Rgba, RgbaImage};

use super::TILE_SIZE;

pub(crate) fn generate_item_fallback_tile(name: &str) -> RgbaImage {
    let mut img: RgbaImage = ImageBuffer::from_pixel(TILE_SIZE, TILE_SIZE, Rgba([0, 0, 0, 0]));

    match name {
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
