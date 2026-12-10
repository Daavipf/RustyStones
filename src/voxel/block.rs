#[repr(u8)]
#[derive(Copy, Clone, Eq, PartialEq, Debug)]
pub enum BlockId {
    Air = 0,
    Grass = 1,
    Dirt = 2,
    Stone = 3,
    Cobblestone = 4,
    Wood = 5,
    Glass = 6,
}

#[derive(Copy, Clone, Debug)]
pub struct BlockDef {
    pub name: &'static str,
    pub solid: bool,
    pub opaque: bool,
    pub transparent: bool,
    pub hardness: f32,
    pub light_emission: u8,
    pub drop: Option<BlockId>,
    pub interactable: bool,
    pub color: [f32; 3],
}

pub const BLOCK_DEFS: [BlockDef; 7] = [
    // 0: Air
    BlockDef {
        name: "Air",
        solid: false,
        opaque: false,
        transparent: true,
        hardness: 0.0,
        light_emission: 0,
        drop: None,
        interactable: false,
        color: [0.0, 0.0, 0.0],
    },
    // 1: Grass
    BlockDef {
        name: "Grass",
        solid: true,
        opaque: true,
        transparent: false,
        hardness: 0.6,
        light_emission: 0,
        drop: Some(BlockId::Dirt),
        interactable: false,
        color: [0.28, 0.68, 0.24],
    },
    // 2: Dirt
    BlockDef {
        name: "Dirt",
        solid: true,
        opaque: true,
        transparent: false,
        hardness: 0.5,
        light_emission: 0,
        drop: Some(BlockId::Dirt),
        interactable: false,
        color: [0.52, 0.36, 0.22],
    },
    // 3: Stone
    BlockDef {
        name: "Stone",
        solid: true,
        opaque: true,
        transparent: false,
        hardness: 1.5,
        light_emission: 0,
        drop: Some(BlockId::Cobblestone),
        interactable: false,
        color: [0.50, 0.52, 0.55],
    },
    // 4: Cobblestone
    BlockDef {
        name: "Cobblestone",
        solid: true,
        opaque: true,
        transparent: false,
        hardness: 2.0,
        light_emission: 0,
        drop: Some(BlockId::Cobblestone),
        interactable: false,
        color: [0.40, 0.42, 0.44],
    },
    // 5: Wood
    BlockDef {
        name: "Wood",
        solid: true,
        opaque: true,
        transparent: false,
        hardness: 1.0,
        light_emission: 0,
        drop: Some(BlockId::Wood),
        interactable: false,
        color: [0.62, 0.45, 0.25],
    },
    // 6: Glass
    BlockDef {
        name: "Glass",
        solid: true,
        opaque: false,
        transparent: true,
        hardness: 0.3,
        light_emission: 0,
        drop: None,
        interactable: false,
        color: [0.82, 0.93, 0.96],
    },
];

impl BlockId {
    #[inline]
    pub const fn def(self) -> &'static BlockDef {
        &BLOCK_DEFS[self as usize]
    }

    #[inline]
    pub const fn is_solid(self) -> bool {
        self.def().solid
    }

    #[inline]
    pub const fn is_opaque(self) -> bool {
        self.def().opaque
    }

    #[inline]
    pub const fn base_color(self) -> [f32; 3] {
        self.def().color
    }
}
