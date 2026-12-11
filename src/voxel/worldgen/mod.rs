pub mod biome;
pub mod config;
pub mod noise;
pub mod pipeline;
pub mod pool;
pub mod terrain;

pub use biome::{
    blend_climate_point, sample_blended_biome, BiomeDescriptor, BiomeId, BlendedBiome, BIOME_COUNT,
    BIOME_TABLE,
};
pub use config::{
    eval_spline, AquiferConfig, CavesConfig, ClimateConfig, DomainWarpConfig, NoiseLayerConfig,
    SkyIslandsConfig, SplinePoint, TerrainConfig, WorldGenConfig,
};
pub use noise::{fbm_2d, fbm_3d, mix_seed, ridged_2d, simplex_2d, simplex_3d, warp_2d};
pub use pipeline::{
    execute_stage, stage_base_terrain, stage_carve_caves, stage_propagate_lighting,
    stage_surface_rules, ChunkSnapshot, NeighborWindow3x3, StageResult, StageTask,
    WorldGenPipeline, DENSITY_CELL_X, DENSITY_CELL_Y, DENSITY_CELL_Z, DENSITY_GRID_LEN,
};
pub use pool::{PooledChunkData, ResourcePool};
pub use terrain::{evaluate_base_density, sample_terrain_column, ColumnSample};

/// Contexto imutável de geração procedural, contendo a seed global e os parâmetros calibrados.
/// Pode ser compartilhado livremente entre threads de geração sem contenção de locks.
#[derive(Copy, Clone, Debug)]
pub struct WorldGenContext {
    pub seed: u64,
    pub config: WorldGenConfig,
    pub climate_seed: u64,
    pub terrain_seed: u64,
    pub island_seed: u64,
    pub cave_seed: u64,
    pub aquifer_seed: u64,
    pub surface_seed: u64,
}

impl WorldGenContext {
    pub const fn new(seed: u64, config: WorldGenConfig) -> Self {
        Self {
            seed,
            config,
            climate_seed: mix_seed(seed, 0x01),
            terrain_seed: mix_seed(seed, 0x02),
            island_seed: mix_seed(seed, 0x03),
            cave_seed: mix_seed(seed, 0x04),
            aquifer_seed: mix_seed(seed, 0x05),
            surface_seed: mix_seed(seed, 0x06),
        }
    }

    pub fn with_default_config(seed: u64) -> Self {
        Self::new(seed, WorldGenConfig::default())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::hint::black_box;
    use std::time::Instant;

    #[test]
    fn test_noise_determinism_by_seed() {
        let seed_a = 202608;
        let seed_b = 991122;

        for i in -32..32 {
            let x = i as f32 * 3.17;
            let y = i as f32 * -2.41;
            let z = i as f32 * 1.73;

            // Mesma seed deve produzir resultados bit-a-bit idênticos
            assert_eq!(
                simplex_2d(seed_a, x, y).to_bits(),
                simplex_2d(seed_a, x, y).to_bits()
            );
            assert_eq!(
                simplex_3d(seed_a, x, y, z).to_bits(),
                simplex_3d(seed_a, x, y, z).to_bits()
            );
            assert_eq!(
                fbm_2d(seed_a, x, y, 0.02, 4, 2.0, 0.5).to_bits(),
                fbm_2d(seed_a, x, y, 0.02, 4, 2.0, 0.5).to_bits()
            );
            assert_eq!(
                fbm_3d(seed_a, x, y, z, 0.03, 3, 2.0, 0.5).to_bits(),
                fbm_3d(seed_a, x, y, z, 0.03, 3, 2.0, 0.5).to_bits()
            );
            assert_eq!(
                ridged_2d(seed_a, x, y, 0.015, 4, 2.1, 0.5).to_bits(),
                ridged_2d(seed_a, x, y, 0.015, 4, 2.1, 0.5).to_bits()
            );
            assert_eq!(
                warp_2d(seed_a, x, y, 0.01, 12.0, 2),
                warp_2d(seed_a, x, y, 0.01, 12.0, 2)
            );
        }

        // Seeds distintas devem divergir
        assert_ne!(
            simplex_2d(seed_a, 12.34, 56.78).to_bits(),
            simplex_2d(seed_b, 12.34, 56.78).to_bits()
        );
        assert_ne!(
            simplex_3d(seed_a, 12.34, 20.0, 56.78).to_bits(),
            simplex_3d(seed_b, 12.34, 20.0, 56.78).to_bits()
        );
    }

    #[test]
    fn test_noise_bounds_and_spline_evaluation() {
        let cfg = WorldGenConfig::default();

        // Verifica clamping e interpolação linear exata da spline
        let pts = &cfg.terrain.continental_spline;
        assert!((eval_spline(pts, -2.0) - -10.0).abs() < 1e-5);
        assert!((eval_spline(pts, 2.0) - 14.0).abs() < 1e-5);
        // Ponto médio entre (-0.12, -1.0) e (0.15, 3.0) -> x = 0.015, y = 1.0
        assert!((eval_spline(pts, 0.015) - 1.0).abs() < 1e-4);

        // Verifica limites teóricos de saída das primitivas
        for x in 0..64 {
            for z in 0..64 {
                let fx = x as f32 * 1.37;
                let fz = z as f32 * 1.91;
                let n2 = simplex_2d(42, fx, fz);
                assert!(
                    (-1.05..=1.05).contains(&n2),
                    "simplex_2d out of bounds: {n2}"
                );

                let r2 = ridged_2d(42, fx, fz, 0.02, 4, 2.1, 0.5);
                assert!((0.0..=1.0).contains(&r2), "ridged_2d out of bounds: {r2}");

                let n3 = simplex_3d(42, fx, 16.5, fz);
                assert!(
                    (-1.05..=1.05).contains(&n3),
                    "simplex_3d out of bounds: {n3}"
                );
            }
        }
    }

    #[test]
    fn bench_simplex_2d_and_3d_latency() {
        let iterations: u32 = 200_000;
        let seed = 202608;

        // Warm-up
        let mut acc = 0.0f32;
        for i in 0..10_000u32 {
            acc += simplex_2d(seed, i as f32 * 0.031, i as f32 * 0.017);
        }
        black_box(acc);

        // Benchmark 2D
        let t0 = Instant::now();
        let mut sum2 = 0.0f32;
        for i in 0..iterations {
            let x = (i & 1023) as f32 * 0.037;
            let y = (i >> 10) as f32 * 0.041;
            sum2 += simplex_2d(seed, black_box(x), black_box(y));
        }
        black_box(sum2);
        let ns_per_2d = t0.elapsed().as_nanos() as f64 / iterations as f64;

        // Benchmark 3D
        let t1 = Instant::now();
        let mut sum3 = 0.0f32;
        for i in 0..iterations {
            let x = (i & 255) as f32 * 0.037;
            let y = ((i >> 8) & 63) as f32 * 0.053;
            let z = (i >> 14) as f32 * 0.041;
            sum3 += simplex_3d(seed, black_box(x), black_box(y), black_box(z));
        }
        black_box(sum3);
        let ns_per_3d = t1.elapsed().as_nanos() as f64 / iterations as f64;

        // Em modo release (`cargo test --release`), o alvo é < 15 ns (2D) e < 40 ns (3D)
        #[cfg(not(debug_assertions))]
        {
            assert!(
                ns_per_2d < 15.0,
                "simplex_2d excedeu 15 ns/amostra: {ns_per_2d:.2} ns"
            );
            assert!(
                ns_per_3d < 40.0,
                "simplex_3d excedeu 40 ns/amostra: {ns_per_3d:.2} ns"
            );
        }

        // Em modo debug apenas garante que não houve regressão catastrófica
        #[cfg(debug_assertions)]
        {
            assert!(ns_per_2d < 500.0 && ns_per_3d < 1500.0);
        }
    }
}
