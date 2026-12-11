use crate::voxel::worldgen::noise::{fbm_2d, mix_seed, warp_2d};
use crate::voxel::worldgen::WorldGenContext;

pub const BIOME_COUNT: usize = 8;

#[repr(u8)]
#[derive(Copy, Clone, Eq, PartialEq, Debug)]
pub enum BiomeId {
    DeepOcean = 0,
    Ocean = 1,
    Beach = 2,
    Plains = 3,
    Forest = 4,
    Savanna = 5,
    Desert = 6,
    Mountains = 7,
}

/// Parâmetros climáticos e de relevo que definem um ponto no espaço (T, U, C).
#[derive(Copy, Clone, Debug)]
pub struct BiomeDescriptor {
    pub id: BiomeId,
    /// Temperatura normalizada `[-1.0, 1.0]`.
    pub temperature: f32,
    /// Umidade normalizada `[-1.0, 1.0]`.
    pub humidity: f32,
    /// Continentalidade normalizada `[-1.0, 1.0]`.
    pub continentalness: f32,
    /// Deslocamento vertical adicional (em blocos) aplicado à superfície do bioma.
    pub height_bias: f32,
    /// Multiplicador da amplitude local de picos/vales.
    pub amplitude_mult: f32,
    /// Multiplicador da intensidade de saliências 3D (overhangs).
    pub overhang_mult: f32,
    /// Tintura RGB da vegetação/grama do bioma.
    pub foliage_tint: [f32; 3],
}

/// Resultado contínuo do Kernel Blending (IDW) no espaço climático (T, U, C).
#[derive(Copy, Clone, Debug)]
pub struct BlendedBiome {
    pub dominant: BiomeId,
    pub temperature: f32,
    pub humidity: f32,
    pub continentalness: f32,
    pub height_bias: f32,
    pub amplitude_mult: f32,
    pub overhang_mult: f32,
    pub foliage_tint: [f32; 3],
}

pub const BIOME_TABLE: [BiomeDescriptor; BIOME_COUNT] = [
    // 0: DeepOcean
    BiomeDescriptor {
        id: BiomeId::DeepOcean,
        temperature: -0.10,
        humidity: 0.25,
        continentalness: -0.82,
        height_bias: -3.5,
        amplitude_mult: 0.35,
        overhang_mult: 0.10,
        foliage_tint: [0.30, 0.64, 0.38],
    },
    // 1: Ocean
    BiomeDescriptor {
        id: BiomeId::Ocean,
        temperature: 0.05,
        humidity: 0.20,
        continentalness: -0.42,
        height_bias: -1.5,
        amplitude_mult: 0.45,
        overhang_mult: 0.15,
        foliage_tint: [0.32, 0.70, 0.34],
    },
    // 2: Beach (faixa costeira de transição terra-mar)
    BiomeDescriptor {
        id: BiomeId::Beach,
        temperature: 0.20,
        humidity: 0.05,
        continentalness: -0.12,
        height_bias: -0.6,
        amplitude_mult: 0.25,
        overhang_mult: 0.05,
        foliage_tint: [0.44, 0.76, 0.28],
    },
    // 3: Plains
    BiomeDescriptor {
        id: BiomeId::Plains,
        temperature: 0.12,
        humidity: 0.08,
        continentalness: 0.22,
        height_bias: 0.0,
        amplitude_mult: 0.55,
        overhang_mult: 0.25,
        foliage_tint: [0.36, 0.80, 0.26],
    },
    // 4: Forest
    BiomeDescriptor {
        id: BiomeId::Forest,
        temperature: -0.15,
        humidity: 0.55,
        continentalness: 0.32,
        height_bias: 1.4,
        amplitude_mult: 0.80,
        overhang_mult: 0.45,
        foliage_tint: [0.26, 0.72, 0.24],
    },
    // 5: Savanna
    BiomeDescriptor {
        id: BiomeId::Savanna,
        temperature: 0.58,
        humidity: -0.25,
        continentalness: 0.36,
        height_bias: 0.8,
        amplitude_mult: 0.60,
        overhang_mult: 0.30,
        foliage_tint: [0.66, 0.76, 0.24],
    },
    // 6: Desert
    BiomeDescriptor {
        id: BiomeId::Desert,
        temperature: 0.82,
        humidity: -0.75,
        continentalness: 0.34,
        height_bias: 0.4,
        amplitude_mult: 0.42,
        overhang_mult: 0.18,
        foliage_tint: [0.74, 0.76, 0.26],
    },
    // 7: Mountains (interior continental elevado)
    BiomeDescriptor {
        id: BiomeId::Mountains,
        temperature: -0.45,
        humidity: -0.05,
        continentalness: 0.78,
        height_bias: 4.5,
        amplitude_mult: 1.45,
        overhang_mult: 1.25,
        foliage_tint: [0.38, 0.68, 0.36],
    },
];

/// Amostra os campos climáticos `(T, U, C)` em `(wx, wz)` e aplica Kernel Blending
/// ponderado pela distância inversa (IDW) na stack para suavizar parâmetros entre biomas.
#[inline]
pub fn sample_blended_biome(
    ctx: &WorldGenContext,
    wx: f32,
    wz: f32,
    continentalness_override: Option<f32>,
) -> BlendedBiome {
    let c_cfg = &ctx.config.climate;
    let (warped_x, warped_z) = warp_2d(
        ctx.climate_seed,
        wx,
        wz,
        c_cfg.warp.frequency,
        c_cfg.warp.amplitude,
        c_cfg.warp.octaves,
    );

    let temp = fbm_2d(
        mix_seed(ctx.climate_seed, 0x11),
        warped_x,
        warped_z,
        c_cfg.temperature.frequency,
        c_cfg.temperature.octaves,
        c_cfg.temperature.lacunarity,
        c_cfg.temperature.gain,
    )
    .clamp(-1.0, 1.0);

    let humid = fbm_2d(
        mix_seed(ctx.climate_seed, 0x22),
        warped_x,
        warped_z,
        c_cfg.humidity.frequency,
        c_cfg.humidity.octaves,
        c_cfg.humidity.lacunarity,
        c_cfg.humidity.gain,
    )
    .clamp(-1.0, 1.0);

    let cont = continentalness_override.unwrap_or_else(|| {
        fbm_2d(
            mix_seed(ctx.climate_seed, 0x33),
            warped_x,
            warped_z,
            c_cfg.continentalness.frequency,
            c_cfg.continentalness.octaves,
            c_cfg.continentalness.lacunarity,
            c_cfg.continentalness.gain,
        )
        .clamp(-1.0, 1.0)
    });

    blend_climate_point(temp, humid, cont, c_cfg.blend_sharpness)
}

/// Interpola puramente os descritores de bioma dado um ponto `(T, U, C)` usando Kernel IDW.
/// Zero alocações dinâmicas (opera exclusivamente sobre arrays fixos na stack).
#[inline]
pub fn blend_climate_point(
    temperature: f32,
    humidity: f32,
    continentalness: f32,
    sharpness: f32,
) -> BlendedBiome {
    let power = sharpness.max(1.0);
    let mut weights = [0.0f32; BIOME_COUNT];
    let mut weight_sum = 0.0f32;
    let mut best_weight = -1.0f32;
    let mut dominant = BiomeId::Plains;

    for (i, b) in BIOME_TABLE.iter().enumerate() {
        let dt = temperature - b.temperature;
        let du = humidity - b.humidity;
        // Peso maior no eixo de continentalidade para preservar costas e bacias oceânicas
        let dc = (continentalness - b.continentalness) * 1.45;
        let dist_sq = dt * dt + du * du + dc * dc;

        if dist_sq <= 1e-6 {
            return BlendedBiome {
                dominant: b.id,
                temperature,
                humidity,
                continentalness,
                height_bias: b.height_bias,
                amplitude_mult: b.amplitude_mult,
                overhang_mult: b.overhang_mult,
                foliage_tint: b.foliage_tint,
            };
        }

        let w = 1.0 / dist_sq.powf(power * 0.5);
        weights[i] = w;
        weight_sum += w;

        if w > best_weight {
            best_weight = w;
            dominant = b.id;
        }
    }

    let inv_sum = if weight_sum > 0.0 {
        1.0 / weight_sum
    } else {
        1.0
    };

    let mut height_bias = 0.0;
    let mut amplitude_mult = 0.0;
    let mut overhang_mult = 0.0;
    let mut tint_r = 0.0;
    let mut tint_g = 0.0;
    let mut tint_b = 0.0;

    for (i, b) in BIOME_TABLE.iter().enumerate() {
        let nw = weights[i] * inv_sum;
        height_bias += b.height_bias * nw;
        amplitude_mult += b.amplitude_mult * nw;
        overhang_mult += b.overhang_mult * nw;
        tint_r += b.foliage_tint[0] * nw;
        tint_g += b.foliage_tint[1] * nw;
        tint_b += b.foliage_tint[2] * nw;
    }

    BlendedBiome {
        dominant,
        temperature,
        humidity,
        continentalness,
        height_bias,
        amplitude_mult,
        overhang_mult,
        foliage_tint: [tint_r, tint_g, tint_b],
    }
}
