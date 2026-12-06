use super::WorldService;
use crate::domain::ports::TerrainGenerator;

impl<G: TerrainGenerator> WorldService<G> {
    #[inline]
    pub fn generator(&self) -> &G {
        &self.generator
    }
}
