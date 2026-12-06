use super::AO_CURVE;
use crate::domain::ports::WorldAccess;

/// Calcula `(ao_factor, smooth_sky_light)` para um canto específico de uma face,
/// amostrando os 4 voxels no plano adjacente na direção da normal (`(nx, ny, nz)`).
#[inline]
pub(super) fn sample_corner_lighting(
    world: &impl WorldAccess,
    nx: i32,
    ny: i32,
    nz: i32,
    normal: [i32; 3],
    corner: [f32; 3],
) -> (f32, f32) {
    // Direções tangentes (-1 ou +1) apontando para o canto nos dois eixos perpendiculares à normal
    let mut tangent_a = [0i32; 3];
    let mut tangent_b = [0i32; 3];
    let mut axis_idx = 0;

    for axis in 0..3 {
        if normal[axis] == 0 {
            let sign = if corner[axis] > 0.5 { 1 } else { -1 };
            if axis_idx == 0 {
                tangent_a[axis] = sign;
                axis_idx = 1;
            } else {
                tangent_b[axis] = sign;
            }
        }
    }

    let s1_pos = [nx + tangent_a[0], ny + tangent_a[1], nz + tangent_a[2]];
    let s2_pos = [nx + tangent_b[0], ny + tangent_b[1], nz + tangent_b[2]];
    let c_pos = [
        nx + tangent_a[0] + tangent_b[0],
        ny + tangent_a[1] + tangent_b[1],
        nz + tangent_a[2] + tangent_b[2],
    ];

    let s1_opaque = world.get_block(s1_pos[0], s1_pos[1], s1_pos[2]).is_opaque();
    let s2_opaque = world.get_block(s2_pos[0], s2_pos[1], s2_pos[2]).is_opaque();
    let c_opaque = world.get_block(c_pos[0], c_pos[1], c_pos[2]).is_opaque();

    let ao_level = if s1_opaque && s2_opaque {
        0
    } else {
        3 - (s1_opaque as usize + s2_opaque as usize + c_opaque as usize)
    };

    // Smooth skylight: média dos vizinhos abertos no plano da face
    let center_light = world.get_sky_light(nx, ny, nz) as f32;
    let mut light_sum = center_light;
    let mut sample_count = 1.0;

    if !s1_opaque {
        light_sum += world.get_sky_light(s1_pos[0], s1_pos[1], s1_pos[2]) as f32;
        sample_count += 1.0;
    }
    if !s2_opaque {
        light_sum += world.get_sky_light(s2_pos[0], s2_pos[1], s2_pos[2]) as f32;
        sample_count += 1.0;
    }
    // Só inclui o voxel diagonal se a luz não estiver bloqueada pelos dois lados ortogonais
    if !(s1_opaque && s2_opaque) && !c_opaque {
        light_sum += world.get_sky_light(c_pos[0], c_pos[1], c_pos[2]) as f32;
        sample_count += 1.0;
    }

    let normalized_sky = ((light_sum / sample_count) / 15.0).clamp(0.0, 1.0);
    (AO_CURVE[ao_level], normalized_sky)
}
