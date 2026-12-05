/*use crate::domain::block::BlockId;
use crate::domain::chunk::{Chunk, CHUNK_DEPTH, CHUNK_HEIGHT, CHUNK_WIDTH};
use crate::domain::ports::TerrainGenerator;
use crate::infrastructure::noise::SeededNoise;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Biome {
    Plains,
    Forest,
    Desert,
}

pub struct ProceduralWorldGenerator {
    pub seed: u64,
    elevation_noise: SeededNoise,
    temp_noise: SeededNoise,
    moisture_noise: SeededNoise,
    cave_noise: SeededNoise,
    detail_noise: SeededNoise,
}

impl ProceduralWorldGenerator {
    pub fn new(seed: u64) -> Self {
        Self {
            seed,
            elevation_noise: SeededNoise::new(seed),
            temp_noise: SeededNoise::new(seed.wrapping_add(0x1234_5678_9ABC_DEF0)),
            moisture_noise: SeededNoise::new(seed.wrapping_add(0x0FED_CBA9_8765_4321)),
            cave_noise: SeededNoise::new(seed.wrapping_add(0xDEAD_BEEF_CAFE_BABE)),
            detail_noise: SeededNoise::new(seed.wrapping_add(0x55AA_55AA_33CC_33CC)),
        }
    }

    #[inline]
    fn sample_column(&self, wx: i32, wz: i32) -> (usize, Biome) {
        let fx = wx as f32;
        let fz = wz as f32;

        // 1. Mapa de Temperatura e Umidade para determinar o bioma
        let temp = self.temp_noise.fbm2d(fx * 0.0045, fz * 0.0045, 2, 2.0, 0.5);
        let moisture = self
            .moisture_noise
            .fbm2d(fx * 0.0045, fz * 0.0045, 2, 2.0, 0.5);

        let biome = if temp > 0.62 && moisture < 0.45 {
            Biome::Desert
        } else if moisture > 0.52 {
            Biome::Forest
        } else {
            Biome::Plains
        };

        // 2. Mapa de Elevação (FBM de 3 oitavas -> Y = 12..42)
        let base_fbm = self
            .elevation_noise
            .fbm2d(fx * 0.012, fz * 0.012, 3, 2.1, 0.48);

        // Suaviza o deserto para dunas amplas e acentua colinas na floresta/planície
        let shaped = match biome {
            Biome::Desert => base_fbm.powf(1.35) * 0.65,
            Biome::Plains => base_fbm.powf(1.2) * 0.85,
            Biome::Forest => base_fbm,
        };

        let height = (12.0 + shaped * 30.0).round() as usize;
        (height.clamp(12, 42), biome)
    }

    /// Calcula uma altura segura de spawn sobre o solo na coordenada (wx, wz)
    pub fn surface_height_at(&self, wx: i32, wz: i32) -> f32 {
        let (surface_y, _) = self.sample_column(wx, wz);
        (surface_y + 2) as f32
    }

    #[inline]
    fn is_cave(&self, wx: i32, wy: usize, wz: i32, surface_y: usize) -> bool {
        // Preserva bedrock (Y=0) e a crosta superficial (2 blocos abaixo do topo)
        if wy <= 1 || wy + 2 >= surface_y {
            return false;
        }
        let n = self
            .cave_noise
            .noise3d(wx as f32 * 0.065, wy as f32 * 0.085, wz as f32 * 0.065);
        n > 0.44
    }

    fn try_place_tree(
        &self,
        chunk: &mut Chunk,
        lx: usize,
        surface_y: usize,
        lz: usize,
        wx: i32,
        wz: i32,
    ) {
        // Margem de 2 blocos das bordas do chunk evita cortar copas de árvores entre chunks
        if !(2..CHUNK_WIDTH - 2).contains(&lx) || !(2..CHUNK_DEPTH - 2).contains(&lz) {
            return;
        }

        let trunk_height = 4 + ((self.detail_noise.hash2(wx + 19, wz - 31).abs() * 2.0) as usize);
        let top_y = surface_y + trunk_height;
        if top_y + 2 >= CHUNK_HEIGHT {
            return;
        }

        // Tronco
        for dy in 1..=trunk_height {
            chunk.set(lx, surface_y + dy, lz, BlockId::Wood);
        }

        // Copa de folhas (camadas inferiores 5x5 sem cantos, topo 3x3)
        for dy in (trunk_height - 1)..=(trunk_height + 1) {
            let radius: i32 = if dy == trunk_height + 1 { 1 } else { 2 };
            for oz in -radius..=radius {
                for ox in -radius..=radius {
                    if ox == 0 && oz == 0 && dy <= trunk_height {
                        continue; // Não sobrescreve o tronco
                    }
                    // Arredonda os cantos da copa
                    if ox.abs() == radius && oz.abs() == radius && dy != trunk_height - 1 {
                        continue;
                    }
                    let tx = (lx as i32 + ox) as usize;
                    let ty = surface_y + dy;
                    let tz = (lz as i32 + oz) as usize;
                    if chunk.get(tx, ty, tz) == BlockId::Air {
                        chunk.set(tx, ty, tz, BlockId::Leaves);
                    }
                }
            }
        }
    }

    fn try_place_cactus(
        &self,
        chunk: &mut Chunk,
        lx: usize,
        surface_y: usize,
        lz: usize,
        wx: i32,
        wz: i32,
    ) {
        if !(1..CHUNK_WIDTH - 1).contains(&lx) || !(1..CHUNK_DEPTH - 1).contains(&lz) {
            return;
        }
        let h = 2 + ((self.detail_noise.hash2(wx - 7, wz + 13).abs() * 2.0) as usize);
        if surface_y + h >= CHUNK_HEIGHT {
            return;
        }
        for dy in 1..=h {
            chunk.set(lx, surface_y + dy, lz, BlockId::Cactus);
        }
    }
}

impl TerrainGenerator for ProceduralWorldGenerator {
    fn generate(&self, chunk: &mut Chunk) {
        let base_wx = chunk.coord.x * CHUNK_WIDTH as i32;
        let base_wz = chunk.coord.z * CHUNK_DEPTH as i32;

        // 1. Pré-cálculo 16x16 uma única vez por chunk (otimização crítica para CPU)
        let mut height_map = [[0usize; CHUNK_WIDTH]; CHUNK_DEPTH];
        let mut biome_map = [[Biome::Plains; CHUNK_WIDTH]; CHUNK_DEPTH];

        for lz in 0..CHUNK_DEPTH {
            for lx in 0..CHUNK_WIDTH {
                let (h, b) = self.sample_column(base_wx + lx as i32, base_wz + lz as i32);
                height_map[lz][lx] = h;
                biome_map[lz][lx] = b;
            }
        }

        // 2. Preenchimento volumétrico + Cavernas 3D
        for lz in 0..CHUNK_DEPTH {
            let wz = base_wz + lz as i32;
            for lx in 0..CHUNK_WIDTH {
                let wx = base_wx + lx as i32;
                let surface_y = height_map[lz][lx];
                let biome = biome_map[lz][lx];

                // Praias arenosas em áreas baixas (Y <= 15) mesmo fora do deserto
                let is_beach = surface_y <= 15;

                chunk.set(lx, 0, lz, BlockId::Bedrock);

                for y in 1..=surface_y {
                    if self.is_cave(wx, y, wz, surface_y) {
                        continue;
                    }

                    let block = if biome == Biome::Desert || is_beach {
                        if y + 3 >= surface_y {
                            BlockId::Sand
                        } else {
                            BlockId::Stone
                        }
                    } else if y == surface_y {
                        BlockId::Grass
                    } else if y + 3 >= surface_y {
                        BlockId::Dirt
                    } else {
                        BlockId::Stone
                    };

                    chunk.set(lx, y, lz, block);
                }
            }
        }

        // 3. Decoração de superfície (Árvores na Floresta/Planície e Cactos no Deserto)
        for lz in 0..CHUNK_DEPTH {
            let wz = base_wz + lz as i32;
            for lx in 0..CHUNK_WIDTH {
                let wx = base_wx + lx as i32;
                let surface_y = height_map[lz][lx];
                let biome = biome_map[lz][lx];

                if chunk.get(lx, surface_y, lz) == BlockId::Air {
                    continue;
                }

                let spawn_roll = self.detail_noise.hash2(wx, wz);
                match biome {
                    Biome::Forest if spawn_roll > 0.945 => {
                        self.try_place_tree(chunk, lx, surface_y, lz, wx, wz);
                    }
                    Biome::Plains if spawn_roll > 0.992 => {
                        self.try_place_tree(chunk, lx, surface_y, lz, wx, wz);
                    }
                    Biome::Desert if spawn_roll > 0.975 => {
                        self.try_place_cactus(chunk, lx, surface_y, lz, wx, wz);
                    }
                    _ => {}
                }
            }
        }
    }
}
*/
