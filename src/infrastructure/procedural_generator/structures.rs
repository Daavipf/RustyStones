use super::ProceduralWorldGenerator;
use crate::domain::block::BlockId;
use crate::domain::chunk::{Chunk, CHUNK_DEPTH, CHUNK_HEIGHT, CHUNK_WIDTH};

impl ProceduralWorldGenerator {
    pub(super) fn try_place_tree(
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

    pub(super) fn try_place_cactus(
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
