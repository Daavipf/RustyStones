#[repr(u8)]
#[derive(Copy, Clone, Eq, PartialEq, Debug)]
pub enum BlockId {
    Air = 0,
    Grass = 1,
    Dirt = 2,
    Stone = 3,
}

impl BlockId {
    pub fn is_solid(self) -> bool {
        self != BlockId::Air
    }

    pub fn base_color(self) -> [f32; 3] {
        match self {
            BlockId::Air => [0.0, 0.0, 0.0],
            BlockId::Grass => [0.28, 0.68, 0.24],
            BlockId::Dirt => [0.52, 0.36, 0.22],
            BlockId::Stone => [0.50, 0.52, 0.55],
        }
    }
}
