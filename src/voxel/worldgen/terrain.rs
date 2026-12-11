use crate::voxel::worldgen::biome::{sample_blended_biome, BlendedBiome};
use crate::voxel::worldgen::noise::{fbm_2d, fbm_3d, mix_seed, ridged_2d, warp_2d};
use crate::voxel::worldgen::{eval_spline, WorldGenContext};

/// Propriedades topográficas e climáticas avaliadas em uma coluna 2D `(wx, wz)`.
#[derive(Copy, Clone, Debug)]
pub struct ColumnSample {
    /// Altura alvo da superfície `Y_surf(x, z)` em blocos (incluindo escavação de rios).
    pub surface_y: f32,
    /// Fator normalizado de erosão `E in [0.0, 1.0]` (`0.0` = acidentado, `1.0` = plano erodido).
    pub erosion_norm: f32,
    /// Fator de máscara do canal de rio `[0.0, 1.0]` (`1.0` = centro do leito do rio).
    pub river_factor: f32,
    /// Continentalidade amostrada em `[-1.0, 1.0]`.
    pub continentalness: f32,
    /// Bioma contínuo interpolado no ponto `(T, U, C)`.
    pub biome: BlendedBiome,
}

/// Avalia a macro-geografia 2D em `(wx, wz)`:
/// - Continentalness, Erosion e Peaks & Valleys via splines
/// - Canais contínuos de rios via zero-crossing de Peaks & Valleys atenuados por C e altitude
/// - Interpolação suave de parâmetros de relevo entre biomas vizinhos
#[inline]
pub fn sample_terrain_column(ctx: &WorldGenContext, wx: f32, wz: f32) -> ColumnSample {
    let t_cfg = &ctx.config.terrain;
    let (warped_x, warped_z) = warp_2d(
        ctx.terrain_seed,
        wx,
        wz,
        t_cfg.warp.frequency,
        t_cfg.warp.amplitude,
        t_cfg.warp.octaves,
    );

    // 1. Continentalidade (macro-estrutura oceanos <-> ilhas/arquipélagos <-> continentes)
    let cont = fbm_2d(
        mix_seed(ctx.terrain_seed, 0x01),
        warped_x,
        warped_z,
        t_cfg.continentalness.frequency,
        t_cfg.continentalness.octaves,
        t_cfg.continentalness.lacunarity,
        t_cfg.continentalness.gain,
    )
    .clamp(-1.0, 1.0);

    // 2. Erosão (suaviza planícies vs preserva encostas escarpadas)
    let eros = fbm_2d(
        mix_seed(ctx.terrain_seed, 0x02),
        warped_x,
        warped_z,
        t_cfg.erosion.frequency,
        t_cfg.erosion.octaves,
        t_cfg.erosion.lacunarity,
        t_cfg.erosion.gain,
    )
    .clamp(-1.0, 1.0);

    // 3. Peaks & Valleys: campo com sinal cujo zero-crossing define a rede fluvial
    let pv_signed = fbm_2d(
        mix_seed(ctx.terrain_seed, 0x03),
        warped_x,
        warped_z,
        t_cfg.peaks_valleys.frequency,
        t_cfg.peaks_valleys.octaves,
        t_cfg.peaks_valleys.lacunarity,
        t_cfg.peaks_valleys.gain,
    )
    .clamp(-1.0, 1.0);

    let pv_ridged = ridged_2d(
        mix_seed(ctx.terrain_seed, 0x04),
        warped_x,
        warped_z,
        t_cfg.peaks_valleys.frequency,
        t_cfg.peaks_valleys.octaves,
        t_cfg.peaks_valleys.lacunarity,
        t_cfg.peaks_valleys.gain,
    );

    // Combina cristas agudas com o módulo do campo com sinal para alinhar vales ao zero-crossing
    let pv_combined = (pv_ridged * 0.55 + pv_signed.abs() * 0.45).clamp(0.0, 1.0);

    // 4. Transição suave de biomas no espaço climático (T, U, C)
    let biome = sample_blended_biome(ctx, wx, wz, Some(cont));

    let cont_offset = eval_spline(&t_cfg.continental_spline, cont);
    let eros_mult = eval_spline(&t_cfg.erosion_spline, eros);
    let pv_offset = eval_spline(&t_cfg.pv_spline, pv_combined);

    let raw_surface_y = t_cfg.base_height
        + cont_offset
        + biome.height_bias
        + pv_offset * eros_mult * biome.amplitude_mult;

    // 5. Canais contínuos de rios via zero-crossing de `pv_signed`
    let half_w = t_cfg.river_half_width.max(1e-4);
    let zero_dist = pv_signed.abs();
    let river_factor = if zero_dist < half_w {
        // Atenuação perto da costa/oceano (evita trincheiras submarinas) e em picos muito altos
        let coast_atten = smoothstep(-0.14, 0.08, cont);
        let alt_atten = 1.0
            - smoothstep(
                t_cfg.sea_level as f32 + 12.0,
                t_cfg.sea_level as f32 + 24.0,
                raw_surface_y,
            );
        let raw_channel = 1.0 - (zero_dist / half_w);
        let smooth_channel = raw_channel * raw_channel * (3.0 - 2.0 * raw_channel);
        smooth_channel * coast_atten * alt_atten
    } else {
        0.0
    };

    // Rebaixa gradualmente o terreno até abaixo do nível do mar no centro do canal fluvial
    let river_bed_target = (t_cfg.sea_level as f32) - t_cfg.river_depth;
    let surface_y = if river_factor > 0.0 {
        let carved = raw_surface_y - river_factor * t_cfg.river_depth * 2.2;
        let min_bed = river_bed_target.min(raw_surface_y);
        carved.max(min_bed)
    } else {
        raw_surface_y
    };

    // Normaliza erosão de [-1, 1] para [0, 1], garantindo planificação adicional no leito do rio
    let erosion_norm = (((eros + 1.0) * 0.5) + river_factor * 0.45).clamp(0.0, 1.0);

    ColumnSample {
        surface_y,
        erosion_norm,
        river_factor,
        continentalness: cont,
        biome,
    }
}

/// Avalia o campo de densidade base 3D:
/// `D_base(x, y, z) = (Y_surf(x, z) - y) * density_y_scale + D_overhang(x, y, z) * (1 - E)`
#[inline]
pub fn evaluate_base_density(
    ctx: &WorldGenContext,
    col: &ColumnSample,
    wx: f32,
    wy: f32,
    wz: f32,
) -> f32 {
    let t_cfg = &ctx.config.terrain;
    let vertical_term = (col.surface_y - wy) * t_cfg.density_y_scale;

    let detail = fbm_3d(
        mix_seed(ctx.terrain_seed, 0x05),
        wx,
        wy,
        wz,
        t_cfg.detail_3d.frequency,
        t_cfg.detail_3d.octaves,
        t_cfg.detail_3d.lacunarity,
        t_cfg.detail_3d.gain,
    );

    // Saliências são suprimidas em planícies erodidas (E -> 1) e rios, mas preservadas em montanhas (E -> 0)
    let overhang_weight = (1.0 - col.erosion_norm) * (1.0 - col.river_factor);
    let overhang_term =
        detail * t_cfg.overhang_strength * col.biome.overhang_mult * overhang_weight;

    vertical_term + overhang_term
}

#[inline]
fn smoothstep(edge0: f32, edge1: f32, x: f32) -> f32 {
    let span = edge1 - edge0;
    if span <= 1e-6 {
        return if x >= edge1 { 1.0 } else { 0.0 };
    }
    let t = ((x - edge0) / span).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}
