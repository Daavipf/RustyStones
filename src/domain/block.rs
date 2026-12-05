#[repr(u8)]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum BlockId {
    Air = 0,
    Grass = 1,
    Dirt = 2,
    Stone = 3,
    Sand = 4,
    Wood = 5,
    Leaves = 6,
    Cactus = 7,
    Bedrock = 8,
}

#[derive(Debug, Clone, Copy)]
pub struct BlockProperties {
    pub solid: bool,
    pub breakable: bool,
    pub contact_damage: f32,
    pub damage_interval: f32,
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
            BlockId::Sand => [0.86, 0.82, 0.56],
            BlockId::Wood => [0.40, 0.26, 0.13],
            BlockId::Leaves => [0.16, 0.52, 0.16],
            BlockId::Cactus => [0.14, 0.58, 0.22],
            BlockId::Bedrock => [0.18, 0.18, 0.20],
        }
    }

    #[inline]
    pub fn name(self) -> &'static str {
        match self {
            BlockId::Air => "Ar",
            BlockId::Grass => "Grama",
            BlockId::Dirt => "Terra",
            BlockId::Stone => "Pedra",
            BlockId::Sand => "Areia",
            BlockId::Wood => "Madeira",
            BlockId::Leaves => "Folhas",
            BlockId::Cactus => "Cacto",
            BlockId::Bedrock => "Rocha Matriz",
        }
    }

    #[inline]
    pub fn is_breakable(self) -> bool {
        !matches!(self, BlockId::Air | BlockId::Bedrock)
    }

    #[inline]
    pub fn drop_block(self) -> Option<BlockId> {
        match self {
            BlockId::Air | BlockId::Bedrock => None,
            BlockId::Grass => Some(BlockId::Dirt),
            other => Some(other),
        }
    }

    #[inline]
    pub fn properties(self) -> BlockProperties {
        match self {
            BlockId::Air => BlockProperties {
                solid: false,
                breakable: false,
                contact_damage: 0.0,
                damage_interval: 0.0,
            },
            BlockId::Bedrock => BlockProperties {
                solid: true,
                breakable: false,
                contact_damage: 0.0,
                damage_interval: 0.0,
            },
            BlockId::Cactus => BlockProperties {
                solid: true,
                breakable: true,
                contact_damage: 1.0, // Meio coração de dano por contato
                damage_interval: 0.72,
            },
            _ => BlockProperties {
                solid: true,
                breakable: true,
                contact_damage: 0.0,
                damage_interval: 0.0,
            },
        }
    }

    /// Atenuação de luz (0..=15) causada por este bloco.
    /// - `0`: Totalmente transparente (`Air`)
    /// - `1`: Translúcido (`Leaves` — filtra luz solar gradualmente)
    /// - `15`: Totalmente opaco
    #[inline]
    pub fn light_opacity(self) -> u8 {
        match self {
            BlockId::Air => 0,
            BlockId::Leaves => 1,
            _ => 15,
        }
    }

    #[inline]
    pub fn is_opaque(self) -> bool {
        self.light_opacity() >= 15
    }
}
