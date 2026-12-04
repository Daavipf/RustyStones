#[repr(u8)]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum BlockId {
    Air = 0,
    Grass = 1,
    Dirt = 2,
    Stone = 3,
}

impl BlockId {
    #[inline]
    pub fn is_solid(self) -> bool {
        self != BlockId::Air
    }

    #[inline]
    pub fn color(self) -> [f32; 3] {
        match self {
            BlockId::Air => [0.0, 0.0, 0.0],
            BlockId::Grass => [0.24, 0.65, 0.22],
            BlockId::Dirt => [0.48, 0.32, 0.19],
            BlockId::Stone => [0.45, 0.45, 0.48],
        }
    }

    #[inline]
    pub fn name(self) -> &'static str {
        match self {
            BlockId::Air => "Ar",
            BlockId::Grass => "Grama",
            BlockId::Dirt => "Terra",
            BlockId::Stone => "Pedra",
        }
    }
}
