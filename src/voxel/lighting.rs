use super::block::BlockId;
use super::world::VoxelWorld;

pub const MAX_SKYLIGHT: u8 = 15;

/// Calcula o fator de Ambient Occlusion (AO) de 0..3 para um vértice de face voxel.
/// `side1`, `side2` e `corner` indicam se os 3 blocos adjacentes no plano da face são opacos.
#[inline]
pub fn vertex_ao_level(side1: bool, side2: bool, corner: bool) -> u8 {
    if side1 && side2 {
        0
    } else {
        3 - (side1 as u8 + side2 as u8 + corner as u8)
    }
}

#[inline]
pub fn ao_factor(level: u8) -> f32 {
    match level {
        0 => 0.42,
        1 => 0.62,
        2 => 0.81,
        _ => 1.00,
    }
}

/// Curva perceptual não-linear de skylight (0..15) semelhante ao modelo clássico voxel.
#[inline]
pub fn skylight_factor(level: u8) -> f32 {
    const TABLE: [f32; 16] = [
        0.08, 0.11, 0.14, 0.18, 0.22, 0.27, 0.33, 0.40, 0.48, 0.57, 0.67, 0.77, 0.86, 0.93, 0.97,
        1.00,
    ];
    TABLE[(level.min(MAX_SKYLIGHT)) as usize]
}

/// Calcula a iluminação suave por vértice combinando AO de vizinhança e média de skylight.
pub fn compute_vertex_light(
    world: &VoxelWorld,
    face_voxel: [i32; 3],
    t1: [i32; 3],
    t2: [i32; 3],
) -> f32 {
    let [vx, vy, vz] = face_voxel;

    let b_s1 = world.get_block(vx + t1[0], vy + t1[1], vz + t1[2]);
    let b_s2 = world.get_block(vx + t2[0], vy + t2[1], vz + t2[2]);
    let b_cr = world.get_block(vx + t1[0] + t2[0], vy + t1[1] + t2[1], vz + t1[2] + t2[2]);

    let s1_occ = is_occluder(b_s1);
    let s2_occ = is_occluder(b_s2);
    let cr_occ = is_occluder(b_cr);

    let ao = ao_factor(vertex_ao_level(s1_occ, s2_occ, cr_occ));

    // Média suave de skylight entre o voxel da face e os vizinhos não-opacos ao redor do vértice
    let mut sky_sum = world.get_skylight(vx, vy, vz) as u32;
    let mut sky_count = 1u32;

    if !s1_occ {
        sky_sum += world.get_skylight(vx + t1[0], vy + t1[1], vz + t1[2]) as u32;
        sky_count += 1;
    }
    if !s2_occ {
        sky_sum += world.get_skylight(vx + t2[0], vy + t2[1], vz + t2[2]) as u32;
        sky_count += 1;
    }
    if !cr_occ && !(s1_occ && s2_occ) {
        sky_sum +=
            world.get_skylight(vx + t1[0] + t2[0], vy + t1[1] + t2[1], vz + t1[2] + t2[2]) as u32;
        sky_count += 1;
    }

    let avg_sky = (sky_sum / sky_count) as u8;
    ao * skylight_factor(avg_sky)
}

#[inline]
fn is_occluder(block: BlockId) -> bool {
    block.is_opaque()
}
