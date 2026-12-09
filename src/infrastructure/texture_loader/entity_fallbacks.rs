use image::{ImageBuffer, Rgba, RgbaImage};

use super::entity_atlas::EntitySkinKey;

fn fill_rect(img: &mut RgbaImage, x: u32, y: u32, w: u32, h: u32, color: Rgba<u8>) {
    for py in y..(y + h).min(img.height()) {
        for px in x..(x + w).min(img.width()) {
            img.put_pixel(px, py, color);
        }
    }
}

fn fill_box_region(
    img: &mut RgbaImage,
    tex_x: u32,
    tex_y: u32,
    w: u32,
    h: u32,
    d: u32,
    base: Rgba<u8>,
    shade: Rgba<u8>,
) {
    // Top & Bottom
    fill_rect(img, tex_x + d, tex_y, w, d, base);
    fill_rect(img, tex_x + d + w, tex_y, w, d, shade);
    // Sides, Front & Back
    fill_rect(img, tex_x, tex_y + d, d * 2 + w * 2, h, base);
}

pub(super) fn generate_entity_fallback_skin(key: EntitySkinKey) -> RgbaImage {
    let (w, h) = key.default_dimensions();
    let mut img: RgbaImage = ImageBuffer::from_pixel(w, h, Rgba([0, 0, 0, 0]));

    match key {
        EntitySkinKey::Pig => {
            let pink = Rgba([240, 165, 162, 255]);
            let pink_dark = Rgba([214, 134, 132, 255]);
            let snout_pink = Rgba([248, 185, 183, 255]);
            let nostril = Rgba([115, 62, 62, 255]);
            let white = Rgba([255, 255, 255, 255]);
            let pupil = Rgba([28, 28, 32, 255]);

            // Cabeça (0, 0) - 8x8x8
            fill_box_region(&mut img, 0, 0, 8, 8, 8, pink, pink_dark);
            // Olhos na face frontal (x: 8..16, y: 8..16)
            img.put_pixel(8, 11, white);
            img.put_pixel(9, 11, pupil);
            img.put_pixel(14, 11, pupil);
            img.put_pixel(15, 11, white);
            // Focinho (16, 16) - 4x3x1
            fill_box_region(&mut img, 16, 16, 4, 3, 1, snout_pink, pink_dark);
            img.put_pixel(17, 18, nostril);
            img.put_pixel(20, 18, nostril);
            // Corpo (28, 8) - 10x16x8
            fill_box_region(&mut img, 28, 8, 10, 16, 8, pink, pink_dark);
            // Pernas (0, 16) - 4x6x4
            fill_box_region(&mut img, 0, 16, 4, 6, 4, pink, pink_dark);
        }
        EntitySkinKey::Sheep => {
            let skin = Rgba([232, 198, 178, 255]);
            let skin_dark = Rgba([198, 162, 144, 255]);
            let nose = Rgba([218, 152, 152, 255]);
            let white = Rgba([255, 255, 255, 255]);
            let pupil = Rgba([32, 32, 36, 255]);

            // Cabeça (0, 0) - 6x6x8
            fill_box_region(&mut img, 0, 0, 6, 6, 8, skin, skin_dark);
            // Olhos na face frontal (x: 8..14, y: 8..14)
            img.put_pixel(8, 10, white);
            img.put_pixel(9, 10, pupil);
            img.put_pixel(12, 10, pupil);
            img.put_pixel(13, 10, white);
            // Focinho
            fill_rect(&mut img, 10, 12, 2, 2, nose);
            // Corpo tosado (28, 8) - 8x16x6
            fill_box_region(&mut img, 28, 8, 8, 16, 6, skin, skin_dark);
            // Pernas (0, 16) - 4x12x4
            fill_box_region(&mut img, 0, 16, 4, 12, 4, skin, skin_dark);
        }
        EntitySkinKey::SheepFur => {
            let wool = Rgba([244, 244, 242, 255]);
            let wool_shade = Rgba([224, 224, 220, 255]);

            // Touca de lã na cabeça (0, 0) - 6x6x6
            fill_box_region(&mut img, 0, 0, 6, 6, 6, wool, wool_shade);
            // Casaco de lã do corpo (28, 8) - 8x16x6
            fill_box_region(&mut img, 28, 8, 8, 16, 6, wool, wool_shade);
            // Lã superior das pernas (0, 16) - 4x6x4
            fill_box_region(&mut img, 0, 16, 4, 6, 4, wool, wool_shade);
        }
        EntitySkinKey::Zombie => {
            let zombie_skin = Rgba([86, 134, 72, 255]);
            let zombie_skin_dark = Rgba([64, 104, 54, 255]);
            let eye_socket = Rgba([24, 34, 22, 255]);
            let shirt = Rgba([42, 138, 136, 255]);
            let shirt_dark = Rgba([30, 106, 104, 255]);
            let pants = Rgba([62, 54, 128, 255]);
            let pants_dark = Rgba([46, 40, 98, 255]);

            // Cabeça (0, 0) - 8x8x8
            fill_box_region(&mut img, 0, 0, 8, 8, 8, zombie_skin, zombie_skin_dark);
            // Olhos na face frontal (x: 8..16, y: 8..16)
            fill_rect(&mut img, 9, 11, 2, 1, eye_socket);
            fill_rect(&mut img, 13, 11, 2, 1, eye_socket);
            // Tronco (16, 16) - 8x12x4
            fill_box_region(&mut img, 16, 16, 8, 12, 4, shirt, shirt_dark);
            // Pernas (0, 16) - 4x12x4 e (16, 48) - 4x12x4
            fill_box_region(&mut img, 0, 16, 4, 12, 4, pants, pants_dark);
            fill_box_region(&mut img, 16, 48, 4, 12, 4, pants, pants_dark);
            // Braços (40, 16) - 4x12x4 e (32, 48) - 4x12x4
            fill_box_region(&mut img, 40, 16, 4, 12, 4, zombie_skin, zombie_skin_dark);
            fill_box_region(&mut img, 32, 48, 4, 12, 4, zombie_skin, zombie_skin_dark);
        }
    }

    img
}
