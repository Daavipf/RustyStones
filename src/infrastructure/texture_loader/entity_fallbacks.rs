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
        EntitySkinKey::Player => {
            let skin = Rgba([214, 164, 128, 255]);
            let skin_shade = Rgba([186, 136, 102, 255]);
            let hair = Rgba([68, 44, 28, 255]);
            let hair_dark = Rgba([52, 33, 20, 255]);
            let eye_white = Rgba([248, 248, 250, 255]);
            let eye_iris = Rgba([56, 98, 178, 255]);
            let mouth = Rgba([150, 92, 68, 255]);
            let beard = Rgba([106, 70, 48, 255]);

            let shirt = Rgba([42, 152, 158, 255]);
            let shirt_shade = Rgba([30, 118, 124, 255]);
            let shirt_collar = Rgba([32, 132, 138, 255]);

            let pants = Rgba([58, 66, 142, 255]);
            let pants_shade = Rgba([42, 48, 112, 255]);
            let shoe = Rgba([72, 72, 76, 255]);
            let shoe_sole = Rgba([46, 46, 50, 255]);

            // 1. Cabeça (0, 0) - 8x8x8
            fill_box_region(&mut img, 0, 0, 8, 8, 8, skin, skin_shade);
            // Topo do cabelo e parte traseira/laterais superiores
            fill_rect(&mut img, 8, 0, 8, 8, hair); // Top
            fill_rect(&mut img, 0, 8, 8, 3, hair); // Right side top
            fill_rect(&mut img, 16, 8, 8, 3, hair); // Left side top
            fill_rect(&mut img, 24, 8, 8, 7, hair_dark); // Back of head
            // Franja na face frontal (x: 8..16, y: 8..16)
            fill_rect(&mut img, 8, 8, 8, 2, hair);
            img.put_pixel(8, 10, hair);
            img.put_pixel(15, 10, hair);
            // Olhos (y=12)
            img.put_pixel(9, 12, eye_white);
            img.put_pixel(10, 12, eye_iris);
            img.put_pixel(13, 12, eye_iris);
            img.put_pixel(14, 12, eye_white);
            // Nariz e boca/barba
            fill_rect(&mut img, 11, 13, 2, 1, skin_shade);
            fill_rect(&mut img, 10, 14, 4, 2, beard);
            fill_rect(&mut img, 11, 14, 2, 1, mouth);

            // Overlay da cabeça (Hat 32, 0) - franja 3D sutil
            fill_rect(&mut img, 40, 8, 8, 1, hair_dark);
            img.put_pixel(41, 9, hair);
            img.put_pixel(46, 9, hair);

            // 2. Tronco (16, 16) - 8x12x4
            fill_box_region(&mut img, 16, 16, 8, 12, 4, shirt, shirt_shade);
            // Gola em V na frente (x: 20..28, y: 20..32)
            fill_rect(&mut img, 22, 20, 4, 1, skin);
            fill_rect(&mut img, 23, 21, 2, 1, skin);
            // Barra da camisa / cinto
            fill_rect(&mut img, 16, 30, 24, 2, shirt_shade);

            // Overlay do tronco (Jacket 16, 32) - detalhes de colarinho e barra
            fill_rect(&mut img, 21, 36, 1, 2, shirt_collar);
            fill_rect(&mut img, 26, 36, 1, 2, shirt_collar);
            fill_rect(&mut img, 20, 46, 8, 1, shirt_shade);

            // 3. Braço Direito (40, 16) - 4x12x4 e Braço Esquerdo (32, 48) - 4x12x4
            for (ax, ay) in [(40, 16), (32, 48)] {
                fill_box_region(&mut img, ax, ay, 4, 12, 4, skin, skin_shade);
                // Manga da camisa nos 4 pixels superiores do braço
                fill_rect(&mut img, ax + 4, ay, 4, 4, shirt);
                fill_rect(&mut img, ax, ay + 4, 16, 4, shirt);
                fill_rect(&mut img, ax, ay + 7, 16, 1, shirt_shade);
            }
            // Punho sutil na camada overlay da manga direita (40, 32) e esquerda (48, 48)
            fill_rect(&mut img, 40, 40, 16, 1, shirt_collar);
            fill_rect(&mut img, 48, 56, 16, 1, shirt_collar);

            // 4. Perna Direita (0, 16) - 4x12x4 e Perna Esquerda (16, 48) - 4x12x4
            for (lx, ly) in [(0, 16), (16, 48)] {
                fill_box_region(&mut img, lx, ly, 4, 12, 4, pants, pants_shade);
                // Tênis/botas nos 2 pixels inferiores + sola
                fill_rect(&mut img, lx, ly + 14, 16, 2, shoe);
                fill_rect(&mut img, lx + 8, ly, 4, 4, shoe_sole);
            }
            // Dobra da barra da calça na camada overlay (0, 32) e (0, 48)
            fill_rect(&mut img, 0, 45, 16, 1, pants_shade);
            fill_rect(&mut img, 0, 61, 16, 1, pants_shade);
        }
    }

    img
}
