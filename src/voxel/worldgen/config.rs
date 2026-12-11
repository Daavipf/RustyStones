use crate::voxel::CHUNK_HEIGHT;

/// Ponto de controle `(entrada, saída)` para curvas spline lineares por partes.
#[derive(Copy, Clone, Debug, PartialEq)]
pub struct SplinePoint {
    pub x: f32,
    pub y: f32,
}

impl SplinePoint {
    #[inline]
    pub const fn new(x: f32, y: f32) -> Self {
        Self { x, y }
    }
}

/// Avalia uma curva spline 1D monotônica por interpolação linear por partes (`O(N)` sem alocações).
/// Assume que `points` está ordenado em ordem crescente de `x`.
#[inline]
pub fn eval_spline(points: &[SplinePoint], x: f32) -> f32 {
    let len = points.len();
    if len == 0 {
        return 0.0;
    }
    if len == 1 || x <= points[0].x {
        return points[0].y;
    }
    let last = points[len - 1];
    if x >= last.x {
        return last.y;
    }

    let mut i = 0;
    while i + 1 < len {
        let p0 = points[i];
        let p1 = points[i + 1];
        if x <= p1.x {
            let span = p1.x - p0.x;
            if span <= 1e-6 {
                return p0.y;
            }
            let t = (x - p0.x) / span;
            return p0.y + (p1.y - p0.y) * t;
        }
        i += 1;
    }

    last.y
}

#[derive(Copy, Clone, Debug)]
pub struct NoiseLayerConfig {
    pub frequency: f32,
    pub octaves: u8,
    pub lacunarity: f32,
    pub gain: f32,
}

#[derive(Copy, Clone, Debug)]
pub struct DomainWarpConfig {
    pub frequency: f32,
    pub amplitude: f32,
    pub octaves: u8,
}

#[derive(Copy, Clone, Debug)]
pub struct ClimateConfig {
    pub temperature: NoiseLayerConfig,
    pub humidity: NoiseLayerConfig,
    pub continentalness: NoiseLayerConfig,
    pub warp: DomainWarpConfig,
    pub blend_sharpness: f32,
}

#[derive(Copy, Clone, Debug)]
pub struct TerrainConfig {
    pub base_height: f32,
    pub sea_level: i32,
    pub bedrock_height: i32,
    pub continentalness: NoiseLayerConfig,
    pub erosion: NoiseLayerConfig,
    pub peaks_valleys: NoiseLayerConfig,
    pub detail_3d: NoiseLayerConfig,
    pub warp: DomainWarpConfig,
    /// Escala do termo de densidade vertical `(base_height - y) * density_y_scale`.
    pub density_y_scale: f32,
    /// Amplitude do ruído 3D para saliências (overhangs) e arcos naturais.
    pub overhang_strength: f32,
    /// Meia-largura do canal de rio no espaço `|peaks_valleys_signed|` (`[0.01, 0.25]`).
    pub river_half_width: f32,
    /// Profundidade máxima escavada abaixo de `sea_level` no centro do leito do rio.
    pub river_depth: f32,
    /// Curva de continentalidade `[-1.0, 1.0]` -> deslocamento de altura base (em blocos).
    pub continental_spline: [SplinePoint; 6],
    /// Curva de erosão `[-1.0, 1.0]` -> multiplicador de amplitude de relevo.
    pub erosion_spline: [SplinePoint; 5],
    /// Curva de picos e vales `[0.0, 1.0]` (ridged) -> elevação adicional em blocos.
    pub pv_spline: [SplinePoint; 5],
}

#[derive(Copy, Clone, Debug)]
pub struct SkyIslandsConfig {
    pub enabled: bool,
    pub min_y: i32,
    pub max_y: i32,
    pub center_y: f32,
    pub half_thickness: f32,
    pub mask_noise: NoiseLayerConfig,
    pub density_noise: NoiseLayerConfig,
    pub mask_threshold: f32,
    pub density_threshold: f32,
}

#[derive(Copy, Clone, Debug)]
pub struct CavesConfig {
    pub enabled: bool,
    pub min_y: i32,
    pub max_y: i32,
    pub surface_buffer: i32,
    pub cheese_noise: NoiseLayerConfig,
    pub cheese_threshold: f32,
    pub spaghetti_a: NoiseLayerConfig,
    pub spaghetti_b: NoiseLayerConfig,
    pub spaghetti_threshold: f32,
}

#[derive(Copy, Clone, Debug)]
pub struct AquiferConfig {
    pub enabled: bool,
    pub cell_size: f32,
    pub min_water_y: i32,
    pub max_water_y: i32,
    pub barrier_thickness: f32,
    pub flood_probability: f32,
}

/// Parâmetros imutáveis e data-driven de toda a pipeline de geração procedural.
#[derive(Copy, Clone, Debug)]
pub struct WorldGenConfig {
    pub world_height: usize,
    pub climate: ClimateConfig,
    pub terrain: TerrainConfig,
    pub sky_islands: SkyIslandsConfig,
    pub caves: CavesConfig,
    pub aquifer: AquiferConfig,
}

impl Default for WorldGenConfig {
    fn default() -> Self {
        Self {
            world_height: CHUNK_HEIGHT,
            climate: ClimateConfig {
                temperature: NoiseLayerConfig {
                    frequency: 0.0032,
                    octaves: 3,
                    lacunarity: 2.02,
                    gain: 0.5,
                },
                humidity: NoiseLayerConfig {
                    frequency: 0.0036,
                    octaves: 3,
                    lacunarity: 2.02,
                    gain: 0.5,
                },
                continentalness: NoiseLayerConfig {
                    frequency: 0.0024,
                    octaves: 3,
                    lacunarity: 2.0,
                    gain: 0.5,
                },
                warp: DomainWarpConfig {
                    frequency: 0.0085,
                    amplitude: 18.0,
                    octaves: 2,
                },
                blend_sharpness: 6.0,
            },
            terrain: TerrainConfig {
                base_height: 22.0,
                sea_level: 18,
                bedrock_height: 1,
                continentalness: NoiseLayerConfig {
                    frequency: 0.0028,
                    octaves: 4,
                    lacunarity: 2.03,
                    gain: 0.5,
                },
                erosion: NoiseLayerConfig {
                    frequency: 0.0055,
                    octaves: 3,
                    lacunarity: 2.05,
                    gain: 0.48,
                },
                peaks_valleys: NoiseLayerConfig {
                    frequency: 0.0115,
                    octaves: 4,
                    lacunarity: 2.1,
                    gain: 0.5,
                },
                detail_3d: NoiseLayerConfig {
                    frequency: 0.032,
                    octaves: 3,
                    lacunarity: 2.05,
                    gain: 0.45,
                },
                warp: DomainWarpConfig {
                    frequency: 0.014,
                    amplitude: 10.0,
                    octaves: 2,
                },
                density_y_scale: 0.14,
                overhang_strength: 0.85,
                river_half_width: 0.065,
                river_depth: 3.5,
                // Calibrado para CHUNK_HEIGHT = 64 (oceano/rios em ~12-17, planícies em ~21-28, montanhas em ~36-46)
                continental_spline: [
                    SplinePoint::new(-1.00, -10.0),
                    SplinePoint::new(-0.45, -6.0),
                    SplinePoint::new(-0.12, -1.0),
                    SplinePoint::new(0.15, 3.0),
                    SplinePoint::new(0.55, 9.0),
                    SplinePoint::new(1.00, 14.0),
                ],
                erosion_spline: [
                    SplinePoint::new(-1.00, 1.45), // Terreno acidentado (baixa erosão)
                    SplinePoint::new(-0.35, 1.15),
                    SplinePoint::new(0.10, 0.75),
                    SplinePoint::new(0.55, 0.40), // Planícies suaves
                    SplinePoint::new(1.00, 0.25),
                ],
                pv_spline: [
                    SplinePoint::new(0.00, -3.5), // Vales e leitos de rio
                    SplinePoint::new(0.30, 0.0),
                    SplinePoint::new(0.58, 3.5),
                    SplinePoint::new(0.82, 8.5),
                    SplinePoint::new(1.00, 13.0), // Cristas agudas
                ],
            },
            sky_islands: SkyIslandsConfig {
                enabled: true,
                min_y: 44,
                max_y: 61,
                center_y: 52.0,
                half_thickness: 7.5,
                mask_noise: NoiseLayerConfig {
                    frequency: 0.0075,
                    octaves: 2,
                    lacunarity: 2.0,
                    gain: 0.5,
                },
                density_noise: NoiseLayerConfig {
                    frequency: 0.042,
                    octaves: 3,
                    lacunarity: 2.05,
                    gain: 0.5,
                },
                mask_threshold: 0.48,
                density_threshold: 0.18,
            },
            caves: CavesConfig {
                enabled: true,
                min_y: 3,
                max_y: 42,
                surface_buffer: 4,
                cheese_noise: NoiseLayerConfig {
                    frequency: 0.036,
                    octaves: 3,
                    lacunarity: 2.02,
                    gain: 0.5,
                },
                cheese_threshold: 0.56,
                spaghetti_a: NoiseLayerConfig {
                    frequency: 0.048,
                    octaves: 2,
                    lacunarity: 2.0,
                    gain: 0.5,
                },
                spaghetti_b: NoiseLayerConfig {
                    frequency: 0.048,
                    octaves: 2,
                    lacunarity: 2.0,
                    gain: 0.5,
                },
                spaghetti_threshold: 0.075,
            },
            aquifer: AquiferConfig {
                enabled: true,
                cell_size: 28.0,
                min_water_y: 8,
                max_water_y: 20,
                barrier_thickness: 0.14,
                flood_probability: 0.62,
            },
        }
    }
}
