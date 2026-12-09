use glam::{Quat, Vec3};
use image::RgbaImage;

use crate::application::mesher::Vertex;
use crate::domain::inventory::FoodType;
use crate::domain::texture_atlas::UvRect;
use crate::infrastructure::texture_loader::TextureAtlas;

#[inline]
pub fn food_tile_name(food: FoodType) -> &'static str {
    match food {
        FoodType::Apple => "apple",
        FoodType::CookedBeef => "cooked_beef",
    }
}

/// Gera uma malha 3D extrudada normalizada no intervalo `[-0.5, 0.5]` em X/Y
/// e `[-half_depth, half_depth]` em Z a partir dos pixels opacos do sprite.
pub fn build_extruded_sprite_mesh(
    img: &RgbaImage,
    uv_rect: UvRect,
    depth_scale: f32,
) -> Vec<Vertex> {
    let w = img.width();
    let h = img.height();
    if w == 0 || h == 0 {
        return Vec::new();
    }

    let is_opaque = |x: i32, y: i32| -> bool {
        if x < 0 || y < 0 || x >= w as i32 || y >= h as i32 {
            return false;
        }
        img.get_pixel(x as u32, y as u32).0[3] >= 128
    };

    let inv_w = 1.0 / w as f32;
    let inv_h = 1.0 / h as f32;
    let half_z = 0.5 * inv_w * depth_scale;

    let du = uv_rect.u_max - uv_rect.u_min;
    let dv = uv_rect.v_max - uv_rect.v_min;

    let mut verts = Vec::with_capacity((w * h * 12) as usize);

    // 1. Face Frontal (+Z) e Face Traseira (-Z) cobrindo o sprite inteiro (descartadas via alpha cutout)
    push_unit_quad(
        &mut verts,
        [
            [-0.5, -0.5, half_z],
            [0.5, -0.5, half_z],
            [0.5, 0.5, half_z],
            [-0.5, 0.5, half_z],
        ],
        [
            [uv_rect.u_min, uv_rect.v_max],
            [uv_rect.u_max, uv_rect.v_max],
            [uv_rect.u_max, uv_rect.v_min],
            [uv_rect.u_min, uv_rect.v_min],
        ],
        0.95,
    );

    push_unit_quad(
        &mut verts,
        [
            [0.5, -0.5, -half_z],
            [-0.5, -0.5, -half_z],
            [-0.5, 0.5, -half_z],
            [0.5, 0.5, -half_z],
        ],
        [
            [uv_rect.u_max, uv_rect.v_max],
            [uv_rect.u_min, uv_rect.v_max],
            [uv_rect.u_min, uv_rect.v_min],
            [uv_rect.u_max, uv_rect.v_min],
        ],
        0.85,
    );

    // 2. Bordas extrudadas (extrude voxelizado nos contornos opacos -> transparentes)
    for py in 0..h as i32 {
        for px in 0..w as i32 {
            if !is_opaque(px, py) {
                continue;
            }

            let x0 = -0.5 + px as f32 * inv_w;
            let x1 = x0 + inv_w;
            // Y invertido: py = 0 está no topo (+0.5)
            let y1 = 0.5 - py as f32 * inv_h;
            let y0 = y1 - inv_h;

            // Centro do texel no UV do atlas para amostrar exatamente a cor do pixel da borda
            let u_mid = uv_rect.u_min + (px as f32 + 0.5) * inv_w * du;
            let v_mid = uv_rect.v_min + (py as f32 + 0.5) * inv_h * dv;
            let texel_uv = [[u_mid, v_mid]; 4];

            // Borda Superior (+Y)
            if !is_opaque(px, py - 1) {
                push_unit_quad(
                    &mut verts,
                    [
                        [x0, y1, half_z],
                        [x1, y1, half_z],
                        [x1, y1, -half_z],
                        [x0, y1, -half_z],
                    ],
                    texel_uv,
                    1.0,
                );
            }
            // Borda Inferior (-Y)
            if !is_opaque(px, py + 1) {
                push_unit_quad(
                    &mut verts,
                    [
                        [x0, y0, -half_z],
                        [x1, y0, -half_z],
                        [x1, y0, half_z],
                        [x0, y0, half_z],
                    ],
                    texel_uv,
                    0.55,
                );
            }
            // Borda Esquerda (-X)
            if !is_opaque(px - 1, py) {
                push_unit_quad(
                    &mut verts,
                    [
                        [x0, y0, -half_z],
                        [x0, y0, half_z],
                        [x0, y1, half_z],
                        [x0, y1, -half_z],
                    ],
                    texel_uv,
                    0.75,
                );
            }
            // Borda Direita (+X)
            if !is_opaque(px + 1, py) {
                push_unit_quad(
                    &mut verts,
                    [
                        [x1, y0, half_z],
                        [x1, y0, -half_z],
                        [x1, y1, -half_z],
                        [x1, y1, half_z],
                    ],
                    texel_uv,
                    0.75,
                );
            }
        }
    }

    verts
}

/// Instancia uma malha extrudada pré-calculada no mundo/viewmodel com posição, rotação, escala e luz.
pub fn emit_extruded_instance(
    dst: &mut Vec<Vertex>,
    template: &[Vertex],
    center: Vec3,
    rot: Quat,
    scale: Vec3,
    sky_light: f32,
) {
    for v in template {
        let local = Vec3::from(v.position) * scale;
        let world_pos = center + (rot * local);
        dst.push(Vertex {
            position: world_pos.to_array(),
            shade: v.shade,
            atlas_uv: v.atlas_uv,
            local_uv: v.local_uv,
            hurt_flash: 0.0,
            sky_light,
            tint_color: [1.0, 1.0, 1.0],
        });
    }
}

#[inline]
fn push_unit_quad(verts: &mut Vec<Vertex>, corners: [[f32; 3]; 4], uvs: [[f32; 2]; 4], shade: f32) {
    const TRI_ORDER: [usize; 6] = [0, 1, 2, 2, 3, 0];
    for &idx in &TRI_ORDER {
        verts.push(Vertex {
            position: corners[idx],
            shade,
            atlas_uv: uvs[idx],
            local_uv: [0.5, 0.5],
            hurt_flash: 0.0,
            sky_light: 1.0,
            tint_color: [1.0, 1.0, 1.0],
        });
    }
}

/// Helper para obter ou construir a malha extrudada de um alimento registrado no `TextureAtlas`.
pub fn generate_food_template(atlas: &TextureAtlas, food: FoodType) -> Vec<Vertex> {
    use crate::domain::inventory::ItemId;
    use crate::domain::texture_atlas::ItemUvProvider;

    let tile_name = food_tile_name(food);
    let Some(img) = atlas.tile_image(tile_name) else {
        return Vec::new();
    };
    let Some(uv) = atlas.get_item_uv(ItemId::Food(food)) else {
        return Vec::new();
    };
    build_extruded_sprite_mesh(img, uv, 1.0)
}
