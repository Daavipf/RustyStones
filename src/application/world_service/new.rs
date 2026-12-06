use super::WorldService;
use crate::domain::ports::TerrainGenerator;
use std::collections::HashMap;

impl<G: TerrainGenerator> WorldService<G> {
    pub fn new(generator: G, render_distance: i32) -> Self {
        Self {
            chunks: HashMap::new(),
            generator,
            render_distance,
        }
    }
}
