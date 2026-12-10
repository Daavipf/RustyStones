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
    Planks = 7,
    CraftingTable = 8,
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
    pub tiles: [usize; 3], // [top, bottom, side]
    pub tint_top: bool,
    pub tint_side: bool,
}

pub const BLOCK_DEFS: [BlockDef; 9] = [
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
        tiles: [0, 0, 0],
        tint_top: false,
        tint_side: false,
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
        color: [0.34, 0.78, 0.28],
        tiles: [1, 3, 2],
        tint_top: true,
        tint_side: true,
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
        tiles: [3, 3, 3],
        tint_top: false,
        tint_side: false,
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
        tiles: [4, 4, 4],
        tint_top: false,
        tint_side: false,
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
        tiles: [5, 5, 5],
        tint_top: false,
        tint_side: false,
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
        tiles: [6, 6, 6],
        tint_top: false,
        tint_side: false,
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
        tiles: [7, 7, 7],
        tint_top: false,
        tint_side: false,
    },
    // 7: Planks
    BlockDef {
        name: "Planks",
        solid: true,
        opaque: true,
        transparent: false,
        hardness: 0.8,
        light_emission: 0,
        drop: Some(BlockId::Planks),
        interactable: false,
        color: [0.76, 0.60, 0.36],
        tiles: [8, 8, 8],
        tint_top: false,
        tint_side: false,
    },
    // 8: CraftingTable
    BlockDef {
        name: "CraftingTable",
        solid: true,
        opaque: true,
        transparent: false,
        hardness: 1.0,
        light_emission: 0,
        drop: Some(BlockId::CraftingTable),
        interactable: true,
        color: [0.70, 0.50, 0.28],
        tiles: [9, 8, 9],
        tint_top: false,
        tint_side: false,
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
    pub const fn face_tile(self, face_idx: usize) -> usize {
        let def = self.def();
        match face_idx {
            0 => def.tiles[0], // +Y Top
            1 => def.tiles[1], // -Y Bottom
            _ => def.tiles[2], // Sides
        }
    }

    /// Calcula a tintura de bioma contínua baseada nas coordenadas mundiais (wx, wz).
    #[inline]
    pub fn face_tint(self, face_idx: usize, wx: f32, wz: f32) -> [f32; 3] {
        let def = self.def();
        let apply = match face_idx {
            0 => def.tint_top,
            1 => false,
            _ => def.tint_side,
        };
        if !apply {
            return [1.0, 1.0, 1.0];
        }

        // Gradiente suave de temperatura/umidade para variar entre planície verdejante e savana dourada
        let temp = ((wx * 0.015).sin() * 0.5 + (wz * 0.015).cos() * 0.5) * 0.5 + 0.5;
        let lush = [0.34, 0.78, 0.26];
        let warm = [0.64, 0.76, 0.24];
        [
            lush[0] * (1.0 - temp) + warm[0] * temp,
            lush[1] * (1.0 - temp) + warm[1] * temp,
            lush[2] * (1.0 - temp) + warm[2] * temp,
        ]
    }
}
