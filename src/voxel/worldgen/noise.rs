// Primitivas determinísticas de ruído contínuo (OpenSimplex2F 2D/3D) e combinadores puros.
// Zero alocações dinâmicas em tempo de execução; projetado para < 15 ns (2D) e < 40 ns (3D).

// Constantes de skew/unskew do simplex 2D
const F2: f32 = 0.366_025_42; // 0.5 * (sqrt(3.0) - 1.0)
const G2: f32 = 0.211_324_87; // (3.0 - sqrt(3.0)) / 6.0

// Constantes de skew/unskew do simplex 3D
const F3: f32 = 1.0 / 3.0;
const G3: f32 = 1.0 / 6.0;

// Rotação ortogonal fixa 2D (~36.87 deg, triângulo pitagórico 3-4-5) para quebrar alinhamento de grade entre oitavas
const ROT2_C: f32 = 0.8;
const ROT2_S: f32 = 0.6;

// Matriz ortonormal fixa 3D (colunas unitárias mutamente ortogonais) para rotação de domínio entre oitavas
const ROT3: [[f32; 3]; 3] = [[0.80, -0.36, 0.48], [0.60, 0.48, -0.64], [0.00, 0.80, 0.60]];

// Tabela compacta de 16 gradientes 2D unitários (potência de 2 -> indexação via máscara `& 15`)
const GRADS_2D: [[f32; 2]; 16] = [
    [1.0, 0.0],
    [0.923_879_5, 0.382_683_43],
    [0.707_106_77, 0.707_106_77],
    [0.382_683_43, 0.923_879_5],
    [0.0, 1.0],
    [-0.382_683_43, 0.923_879_5],
    [-0.707_106_77, 0.707_106_77],
    [-0.923_879_5, 0.382_683_43],
    [-1.0, 0.0],
    [-0.923_879_5, -0.382_683_43],
    [-0.707_106_77, -0.707_106_77],
    [-0.382_683_43, -0.923_879_5],
    [0.0, -1.0],
    [0.382_683_43, -0.923_879_5],
    [0.707_106_77, -0.707_106_77],
    [0.923_879_5, -0.382_683_43],
];

// Tabela compacta de 16 gradientes 3D (12 arestas do cubo + 4 diagonais tetraédricas -> máscara `& 15`)
const GRADS_3D: [[f32; 3]; 16] = [
    [1.0, 1.0, 0.0],
    [-1.0, 1.0, 0.0],
    [1.0, -1.0, 0.0],
    [-1.0, -1.0, 0.0],
    [1.0, 0.0, 1.0],
    [-1.0, 0.0, 1.0],
    [1.0, 0.0, -1.0],
    [-1.0, 0.0, -1.0],
    [0.0, 1.0, 1.0],
    [0.0, -1.0, 1.0],
    [0.0, 1.0, -1.0],
    [0.0, -1.0, -1.0],
    [1.0, 1.0, 0.0],
    [-1.0, 1.0, 0.0],
    [0.0, -1.0, 1.0],
    [0.0, -1.0, -1.0],
];

/// Mistura determinística de 64 bits (SplitMix64) para derivar seeds por camada/oitava.
#[inline(always)]
pub const fn mix_seed(seed: u64, salt: u64) -> u64 {
    let mut z = seed.wrapping_add(salt).wrapping_add(0x9e37_79b9_7f4a_7c15);
    z = (z ^ (z >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
    z = (z ^ (z >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
    z ^ (z >> 31)
}

#[inline(always)]
fn hash_coords_2d(seed: u64, x: i32, y: i32) -> usize {
    let mut h = seed
        ^ (x as u64).wrapping_mul(0x517c_c1b7_2722_0a95)
        ^ (y as u64).wrapping_mul(0x2545_f491_4f6c_dd1d);
    h ^= h >> 33;
    h = h.wrapping_mul(0xff51_afd7_ed55_8ccd);
    h ^= h >> 33;
    (h as usize) & 15
}

#[inline(always)]
fn hash_coords_3d(seed: u64, x: i32, y: i32, z: i32) -> usize {
    let mut h = seed
        ^ (x as u64).wrapping_mul(0x517c_c1b7_2722_0a95)
        ^ (y as u64).wrapping_mul(0x2545_f491_4f6c_dd1d)
        ^ (z as u64).wrapping_mul(0x9e37_79b9_7f4a_7c15);
    h ^= h >> 33;
    h = h.wrapping_mul(0xff51_afd7_ed55_8ccd);
    h ^= h >> 33;
    (h as usize) & 15
}

/// Ruído OpenSimplex2F 2D determinístico no intervalo aproximado `[-1.0, 1.0]`.
#[inline]
pub fn simplex_2d(seed: u64, x: f32, y: f32) -> f32 {
    // 1. Skew do espaço cartesiano para a grade triangular simplex
    let s = (x + y) * F2;
    let i = (x + s).floor() as i32;
    let j = (y + s).floor() as i32;

    let t = (i + j) as f32 * G2;
    let x0 = x - (i as f32 - t);
    let y0 = y - (j as f32 - t);

    // 2. Determina qual triângulo simplex contém o ponto
    let (i1, j1) = if x0 > y0 { (1, 0) } else { (0, 1) };

    let x1 = x0 - i1 as f32 + G2;
    let y1 = y0 - j1 as f32 + G2;
    let x2 = x0 - 1.0 + 2.0 * G2;
    let y2 = y0 - 1.0 + 2.0 * G2;

    // 3. Contribuição radial `max(0, 0.5 - r^2)^4` dos 3 vértices
    let mut n0 = 0.0;
    let t0 = 0.5 - x0 * x0 - y0 * y0;
    if t0 > 0.0 {
        let t0_2 = t0 * t0;
        let g0 = GRADS_2D[hash_coords_2d(seed, i, j)];
        n0 = t0_2 * t0_2 * (g0[0] * x0 + g0[1] * y0);
    }

    let mut n1 = 0.0;
    let t1 = 0.5 - x1 * x1 - y1 * y1;
    if t1 > 0.0 {
        let t1_2 = t1 * t1;
        let g1 = GRADS_2D[hash_coords_2d(seed, i + i1, j + j1)];
        n1 = t1_2 * t1_2 * (g1[0] * x1 + g1[1] * y1);
    }

    let mut n2 = 0.0;
    let t2 = 0.5 - x2 * x2 - y2 * y2;
    if t2 > 0.0 {
        let t2_2 = t2 * t2;
        let g2 = GRADS_2D[hash_coords_2d(seed, i + 1, j + 1)];
        n2 = t2_2 * t2_2 * (g2[0] * x2 + g2[1] * y2);
    }

    // Fator de normalização para pico unitário [-1, 1]
    99.836_85 * (n0 + n1 + n2)
}

/// Ruído OpenSimplex2F 3D determinístico no intervalo aproximado `[-1.0, 1.0]`.
#[inline]
pub fn simplex_3d(seed: u64, x: f32, y: f32, z: f32) -> f32 {
    // 1. Skew 3D para grade tetraédrica
    let s = (x + y + z) * F3;
    let i = (x + s).floor() as i32;
    let j = (y + s).floor() as i32;
    let k = (z + s).floor() as i32;

    let t = (i + j + k) as f32 * G3;
    let x0 = x - (i as f32 - t);
    let y0 = y - (j as f32 - t);
    let z0 = z - (k as f32 - t);

    // 2. Ordenação de coordenadas para selecionar o tetraedro simplex
    let (i1, j1, k1, i2, j2, k2) = if x0 >= y0 {
        if y0 >= z0 {
            (1, 0, 0, 1, 1, 0)
        } else if x0 >= z0 {
            (1, 0, 0, 1, 0, 1)
        } else {
            (0, 0, 1, 1, 0, 1)
        }
    } else if y0 < z0 {
        (0, 0, 1, 0, 1, 1)
    } else if x0 < z0 {
        (0, 1, 0, 0, 1, 1)
    } else {
        (0, 1, 0, 1, 1, 0)
    };

    let x1 = x0 - i1 as f32 + G3;
    let y1 = y0 - j1 as f32 + G3;
    let z1 = z0 - k1 as f32 + G3;

    let x2 = x0 - i2 as f32 + 2.0 * G3;
    let y2 = y0 - j2 as f32 + 2.0 * G3;
    let z2 = z0 - k2 as f32 + 2.0 * G3;

    let x3 = x0 - 1.0 + 3.0 * G3;
    let y3 = y0 - 1.0 + 3.0 * G3;
    let z3 = z0 - 1.0 + 3.0 * G3;

    // 3. Contribuição dos 4 vértices do tetraedro (kernel r^2 < 0.6 -> ^4)
    let mut sum = 0.0;

    let t0 = 0.6 - x0 * x0 - y0 * y0 - z0 * z0;
    if t0 > 0.0 {
        let t0_2 = t0 * t0;
        let g0 = GRADS_3D[hash_coords_3d(seed, i, j, k)];
        sum += t0_2 * t0_2 * (g0[0] * x0 + g0[1] * y0 + g0[2] * z0);
    }

    let t1 = 0.6 - x1 * x1 - y1 * y1 - z1 * z1;
    if t1 > 0.0 {
        let t1_2 = t1 * t1;
        let g1 = GRADS_3D[hash_coords_3d(seed, i + i1, j + j1, k + k1)];
        sum += t1_2 * t1_2 * (g1[0] * x1 + g1[1] * y1 + g1[2] * z1);
    }

    let t2 = 0.6 - x2 * x2 - y2 * y2 - z2 * z2;
    if t2 > 0.0 {
        let t2_2 = t2 * t2;
        let g2 = GRADS_3D[hash_coords_3d(seed, i + i2, j + j2, k + k2)];
        sum += t2_2 * t2_2 * (g2[0] * x2 + g2[1] * y2 + g2[2] * z2);
    }

    let t3 = 0.6 - x3 * x3 - y3 * y3 - z3 * z3;
    if t3 > 0.0 {
        let t3_2 = t3 * t3;
        let g3 = GRADS_3D[hash_coords_3d(seed, i + 1, j + 1, k + 1)];
        sum += t3_2 * t3_2 * (g3[0] * x3 + g3[1] * y3 + g3[2] * z3);
    }

    32.0 * sum
}

/// Fractal Brownian Motion 2D normalizado em `[-1.0, 1.0]` com Domain Rotation fixa entre oitavas.
#[inline]
pub fn fbm_2d(
    seed: u64,
    x: f32,
    y: f32,
    frequency: f32,
    octaves: u8,
    lacunarity: f32,
    gain: f32,
) -> f32 {
    let mut px = x * frequency;
    let mut py = y * frequency;
    let mut amp = 1.0;
    let mut sum = 0.0;
    let mut norm = 0.0;
    let mut oct_seed = seed;

    for _ in 0..octaves {
        sum += amp * simplex_2d(oct_seed, px, py);
        norm += amp;

        // Rotação ortogonal 2D + escala por lacunaridade para eliminar alinhamento de eixos
        let rx = (px * ROT2_C - py * ROT2_S) * lacunarity;
        let ry = (px * ROT2_S + py * ROT2_C) * lacunarity;
        px = rx;
        py = ry;
        amp *= gain;
        oct_seed = oct_seed.wrapping_add(0x9e37_79b9_7f4a_7c15);
    }

    if norm > 0.0 {
        sum / norm
    } else {
        0.0
    }
}

/// Fractal Brownian Motion 3D normalizado em `[-1.0, 1.0]` com Domain Rotation ortonormal 3D entre oitavas.
#[inline]
#[allow(clippy::too_many_arguments)]
pub fn fbm_3d(
    seed: u64,
    x: f32,
    y: f32,
    z: f32,
    frequency: f32,
    octaves: u8,
    lacunarity: f32,
    gain: f32,
) -> f32 {
    let mut px = x * frequency;
    let mut py = y * frequency;
    let mut pz = z * frequency;
    let mut amp = 1.0;
    let mut sum = 0.0;
    let mut norm = 0.0;
    let mut oct_seed = seed;

    for _ in 0..octaves {
        sum += amp * simplex_3d(oct_seed, px, py, pz);
        norm += amp;

        let rx = (ROT3[0][0] * px + ROT3[0][1] * py + ROT3[0][2] * pz) * lacunarity;
        let ry = (ROT3[1][0] * px + ROT3[1][1] * py + ROT3[1][2] * pz) * lacunarity;
        let rz = (ROT3[2][0] * px + ROT3[2][1] * py + ROT3[2][2] * pz) * lacunarity;
        px = rx;
        py = ry;
        pz = rz;
        amp *= gain;
        oct_seed = oct_seed.wrapping_add(0x9e37_79b9_7f4a_7c15);
    }

    if norm > 0.0 {
        sum / norm
    } else {
        0.0
    }
}

/// Ridged Multifractal 2D (`1.0 - n.abs()`, elevado ao quadrado) no intervalo `[0.0, 1.0]`.
/// Ideal para cristas de montanhas e redes de rios/vales (`peaks_valleys`).
#[inline]
pub fn ridged_2d(
    seed: u64,
    x: f32,
    y: f32,
    frequency: f32,
    octaves: u8,
    lacunarity: f32,
    gain: f32,
) -> f32 {
    let mut px = x * frequency;
    let mut py = y * frequency;
    let mut amp = 1.0;
    let mut weight = 1.0;
    let mut sum = 0.0;
    let mut norm = 0.0;
    let mut oct_seed = seed;

    for _ in 0..octaves {
        let mut signal = 1.0 - simplex_2d(oct_seed, px, py).abs();
        signal = signal * signal * weight;
        weight = (signal * 1.8).clamp(0.0, 1.0);

        sum += signal * amp;
        norm += amp;

        let rx = (px * ROT2_C - py * ROT2_S) * lacunarity;
        let ry = (px * ROT2_S + py * ROT2_C) * lacunarity;
        px = rx;
        py = ry;
        amp *= gain;
        oct_seed = oct_seed.wrapping_add(0x9e37_79b9_7f4a_7c15);
    }

    if norm > 0.0 {
        (sum / norm).clamp(0.0, 1.0)
    } else {
        0.0
    }
}

/// Domain Warping 2D determinístico: retorna `(x + dx, y + dy)` distorcidos por dois campos fBm ortogonais.
#[inline]
pub fn warp_2d(
    seed: u64,
    x: f32,
    y: f32,
    frequency: f32,
    amplitude: f32,
    octaves: u8,
) -> (f32, f32) {
    let seed_x = mix_seed(seed, 0x1a2b_3c4d_5e6f_7081);
    let seed_y = mix_seed(seed, 0x89ab_cdef_0123_4567);
    let dx = fbm_2d(seed_x, x, y, frequency, octaves, 2.02, 0.5) * amplitude;
    let dy = fbm_2d(seed_y, x, y, frequency, octaves, 2.02, 0.5) * amplitude;
    (x + dx, y + dy)
}
