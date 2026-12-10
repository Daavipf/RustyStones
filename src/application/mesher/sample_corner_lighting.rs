use crate::application::world_service::neighborhood::ChunkNeighborhood;

/// Amostra a luz do céu e o Ambient Occlusion (AO) de um vértice da face usando o snapshot 3x3.
#[inline]
pub fn sample_corner_lighting(
    hood: &ChunkNeighborhood<'_>,
    nlx: i32,
    ny: i32,
    nlz: i32,
    normal: [i32; 3],
    corner: [f32; 3],
) -> (f32, f32) {
    // Determina os eixos tangentes à face a partir da normal e da posição do canto
    let (tangent1, tangent2) = if normal[0] != 0 {
        let sy = if corner[1] > 0.5 { 1 } else { -1 };
        let sz = if corner[2] > 0.5 { 1 } else { -1 };
        ([0, sy, 0], [0, 0, sz])
    } else if normal[1] != 0 {
        let sx = if corner[0] > 0.5 { 1 } else { -1 };
        let sz = if corner[2] > 0.5 { 1 } else { -1 };
        ([sx, 0, 0], [0, 0, sz])
    } else {
        let sx = if corner[0] > 0.5 { 1 } else { -1 };
        let sy = if corner[1] > 0.5 { 1 } else { -1 };
        ([sx, 0, 0], [0, sy, 0])
    };

    let s1_x = nlx + tangent1[0];
    let s1_y = ny + tangent1[1];
    let s1_z = nlz + tangent1[2];

    let s2_x = nlx + tangent2[0];
    let s2_y = ny + tangent2[1];
    let s2_z = nlz + tangent2[2];

    let c_x = nlx + tangent1[0] + tangent2[0];
    let c_y = ny + tangent1[1] + tangent2[1];
    let c_z = nlz + tangent1[2] + tangent2[2];

    let s1_block = hood.get_block_local(s1_x, s1_y, s1_z);
    let s2_block = hood.get_block_local(s2_x, s2_y, s2_z);
    let c_block = hood.get_block_local(c_x, c_y, c_z);

    let side1 = s1_block.is_opaque();
    let side2 = s2_block.is_opaque();
    let corner_occ = c_block.is_opaque();

    let ao_level = if side1 && side2 {
        0
    } else {
        3 - (side1 as u8 + side2 as u8 + corner_occ as u8)
    };
    let ao = match ao_level {
        0 => 0.45,
        1 => 0.65,
        2 => 0.82,
        _ => 1.0,
    };

    // Média suave de skylight nos 4 voxels adjacentes ao canto (ignorando opacos)
    let mut light_sum = hood.get_sky_light_local(nlx, ny, nlz) as f32;
    let mut samples = 1.0_f32;

    if !side1 {
        light_sum += hood.get_sky_light_local(s1_x, s1_y, s1_z) as f32;
        samples += 1.0;
    }
    if !side2 {
        light_sum += hood.get_sky_light_local(s2_x, s2_y, s2_z) as f32;
        samples += 1.0;
    }
    if !(side1 && side2) && !corner_occ {
        light_sum += hood.get_sky_light_local(c_x, c_y, c_z) as f32;
        samples += 1.0;
    }

    let avg_sky = (light_sum / samples) / 15.0;
    (ao, avg_sky)
}
