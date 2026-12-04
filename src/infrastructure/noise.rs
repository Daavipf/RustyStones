/// Gerador de ruído determinístico 2D/3D (Gradient/Value Noise com interpolação quíntica)
/// Zero alocações e otimizado para execução em cache L1.
#[derive(Debug, Clone, Copy)]
pub struct SeededNoise {
    seed: u64,
}

impl SeededNoise {
    pub fn new(seed: u64) -> Self {
        Self { seed }
    }

    #[inline]
    pub fn hash2(&self, x: i32, z: i32) -> f32 {
        let mut h = self.seed
            ^ (x as i64 as u64).wrapping_mul(0x9E37_79B9_7F4A_7C15)
            ^ (z as i64 as u64).wrapping_mul(0xC2B2_AE3D_27D4_EB4F);
        h = (h ^ (h >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        h = (h ^ (h >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        h ^= h >> 31;
        // Converte para intervalo [-1.0, 1.0]
        ((h >> 40) as f32 / 16_777_215.0) * 2.0 - 1.0
    }

    #[inline]
    fn hash3(&self, x: i32, y: i32, z: i32) -> f32 {
        let mut h = self.seed
            ^ (x as i64 as u64).wrapping_mul(0x9E37_79B9_7F4A_7C15)
            ^ (y as i64 as u64).wrapping_mul(0x1656_67B1_9E37_79F9)
            ^ (z as i64 as u64).wrapping_mul(0xC2B2_AE3D_27D4_EB4F);
        h = (h ^ (h >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        h = (h ^ (h >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        h ^= h >> 31;
        ((h >> 40) as f32 / 16_777_215.0) * 2.0 - 1.0
    }

    #[inline]
    fn fade(t: f32) -> f32 {
        t * t * t * (t * (t * 6.0 - 15.0) + 10.0)
    }

    #[inline]
    fn lerp(a: f32, b: f32, t: f32) -> f32 {
        a + t * (b - a)
    }

    /// Ruído contínuo 2D no intervalo aproximado [-1.0, 1.0]
    pub fn noise2d(&self, x: f32, z: f32) -> f32 {
        let xi = x.floor() as i32;
        let zi = z.floor() as i32;
        let xf = x - xi as f32;
        let zf = z - zi as f32;

        let u = Self::fade(xf);
        let v = Self::fade(zf);

        let n00 = self.hash2(xi, zi);
        let n10 = self.hash2(xi + 1, zi);
        let n01 = self.hash2(xi, zi + 1);
        let n11 = self.hash2(xi + 1, zi + 1);

        let nx0 = Self::lerp(n00, n10, u);
        let nx1 = Self::lerp(n01, n11, u);
        Self::lerp(nx0, nx1, v)
    }

    /// Ruído contínuo 3D no intervalo aproximado [-1.0, 1.0] (usado para cavernas)
    pub fn noise3d(&self, x: f32, y: f32, z: f32) -> f32 {
        let xi = x.floor() as i32;
        let yi = y.floor() as i32;
        let zi = z.floor() as i32;

        let xf = x - xi as f32;
        let yf = y - yi as f32;
        let zf = z - zi as f32;

        let u = Self::fade(xf);
        let v = Self::fade(yf);
        let w = Self::fade(zf);

        let c000 = self.hash3(xi, yi, zi);
        let c100 = self.hash3(xi + 1, yi, zi);
        let c010 = self.hash3(xi, yi + 1, zi);
        let c110 = self.hash3(xi + 1, yi + 1, zi);
        let c001 = self.hash3(xi, yi, zi + 1);
        let c101 = self.hash3(xi + 1, yi, zi + 1);
        let c011 = self.hash3(xi, yi + 1, zi + 1);
        let c111 = self.hash3(xi + 1, yi + 1, zi + 1);

        let x00 = Self::lerp(c000, c100, u);
        let x10 = Self::lerp(c010, c110, u);
        let x01 = Self::lerp(c001, c101, u);
        let x11 = Self::lerp(c011, c111, u);

        let y0 = Self::lerp(x00, x10, v);
        let y1 = Self::lerp(x01, x11, v);

        Self::lerp(y0, y1, w)
    }

    /// Fractional Brownian Motion (FBM) 2D normalizado para [0.0, 1.0]
    pub fn fbm2d(&self, x: f32, z: f32, octaves: u32, lacunarity: f32, gain: f32) -> f32 {
        let mut sum = 0.0;
        let mut amp = 1.0;
        let mut freq = 1.0;
        let mut max_amp = 0.0;

        for _ in 0..octaves {
            sum += self.noise2d(x * freq, z * freq) * amp;
            max_amp += amp;
            freq *= lacunarity;
            amp *= gain;
        }

        ((sum / max_amp) * 0.5 + 0.5).clamp(0.0, 1.0)
    }
}
