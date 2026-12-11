use crate::voxel::BlockId;

#[repr(u8)]
#[derive(Copy, Clone, Eq, PartialEq, Hash, Debug)]
pub enum ItemId {
    Dirt = 0,
    Grass = 1,
    Stone = 2,
    Cobblestone = 3,
    Wood = 4,
    Planks = 5,
    Glass = 6,
    CraftingTable = 7,
    Stick = 8,
    WoodenPickaxe = 9,
    StonePickaxe = 10,
    RawPorkchop = 11,
    CookedPorkchop = 12,
    RawMutton = 13,
    RottenFlesh = 14,
}

#[derive(Copy, Clone, Debug)]
pub struct ItemDef {
    pub name: &'static str,
    pub short_label: &'static str,
    pub max_stack: u8,
    pub place_block: Option<BlockId>,
    /// `(nutrição_fome, saturação)` quando consumível como alimento.
    pub food: Option<(f32, f32)>,
    pub color: [f32; 3],
    pub tile_idx: usize,
}

pub const ITEM_DEFS: [ItemDef; 15] = [
    // 0: Dirt
    ItemDef {
        name: "Dirt",
        short_label: "DIRT",
        max_stack: 64,
        place_block: Some(BlockId::Dirt),
        food: None,
        color: [0.56, 0.39, 0.25],
        tile_idx: 3,
    },
    // 1: Grass
    ItemDef {
        name: "Grass",
        short_label: "GRAS",
        max_stack: 64,
        place_block: Some(BlockId::Grass),
        food: None,
        color: [0.36, 0.78, 0.28],
        tile_idx: 1,
    },
    // 2: Stone
    ItemDef {
        name: "Stone",
        short_label: "STON",
        max_stack: 64,
        place_block: Some(BlockId::Stone),
        food: None,
        color: [0.55, 0.57, 0.60],
        tile_idx: 4,
    },
    // 3: Cobblestone
    ItemDef {
        name: "Cobblestone",
        short_label: "COBL",
        max_stack: 64,
        place_block: Some(BlockId::Cobblestone),
        food: None,
        color: [0.46, 0.48, 0.50],
        tile_idx: 5,
    },
    // 4: Wood
    ItemDef {
        name: "Wood",
        short_label: "WOOD",
        max_stack: 64,
        place_block: Some(BlockId::Wood),
        food: None,
        color: [0.65, 0.48, 0.28],
        tile_idx: 6,
    },
    // 5: Planks
    ItemDef {
        name: "Planks",
        short_label: "PLNK",
        max_stack: 64,
        place_block: Some(BlockId::Planks),
        food: None,
        color: [0.76, 0.60, 0.36],
        tile_idx: 8,
    },
    // 6: Glass
    ItemDef {
        name: "Glass",
        short_label: "GLAS",
        max_stack: 64,
        place_block: Some(BlockId::Glass),
        food: None,
        color: [0.78, 0.92, 0.96],
        tile_idx: 7,
    },
    // 7: CraftingTable
    ItemDef {
        name: "CraftingTable",
        short_label: "TABL",
        max_stack: 64,
        place_block: Some(BlockId::CraftingTable),
        food: None,
        color: [0.70, 0.50, 0.28],
        tile_idx: 9,
    },
    // 8: Stick
    ItemDef {
        name: "Stick",
        short_label: "STCK",
        max_stack: 64,
        place_block: None,
        food: None,
        color: [0.62, 0.44, 0.22],
        tile_idx: 0,
    },
    // 9: WoodenPickaxe
    ItemDef {
        name: "WoodenPickaxe",
        short_label: "WPIC",
        max_stack: 1,
        place_block: None,
        food: None,
        color: [0.78, 0.61, 0.34],
        tile_idx: 0,
    },
    // 10: StonePickaxe
    ItemDef {
        name: "StonePickaxe",
        short_label: "SPIC",
        max_stack: 1,
        place_block: None,
        food: None,
        color: [0.60, 0.63, 0.68],
        tile_idx: 0,
    },
    // 11: RawPorkchop
    ItemDef {
        name: "RawPorkchop",
        short_label: "PORK",
        max_stack: 64,
        place_block: None,
        food: Some((3.0, 1.8)),
        color: [0.92, 0.56, 0.58],
        tile_idx: 0,
    },
    // 12: CookedPorkchop
    ItemDef {
        name: "CookedPorkchop",
        short_label: "COOK",
        max_stack: 64,
        place_block: None,
        food: Some((8.0, 12.8)),
        color: [0.78, 0.46, 0.28],
        tile_idx: 0,
    },
    // 13: RawMutton
    ItemDef {
        name: "RawMutton",
        short_label: "MUTN",
        max_stack: 64,
        place_block: None,
        food: Some((2.0, 1.2)),
        color: [0.84, 0.38, 0.38],
        tile_idx: 0,
    },
    // 14: RottenFlesh
    ItemDef {
        name: "RottenFlesh",
        short_label: "FLSH",
        max_stack: 64,
        place_block: None,
        food: Some((4.0, 0.8)),
        color: [0.46, 0.58, 0.28],
        tile_idx: 0,
    },
];

impl ItemId {
    #[inline]
    pub const fn def(self) -> &'static ItemDef {
        &ITEM_DEFS[self as usize]
    }

    pub fn from_name(name: &str) -> Option<Self> {
        match name {
            "Dirt" => Some(Self::Dirt),
            "Grass" => Some(Self::Grass),
            "Stone" => Some(Self::Stone),
            "Cobblestone" => Some(Self::Cobblestone),
            "Wood" => Some(Self::Wood),
            "Planks" => Some(Self::Planks),
            "Glass" => Some(Self::Glass),
            "CraftingTable" => Some(Self::CraftingTable),
            "Stick" => Some(Self::Stick),
            "WoodenPickaxe" => Some(Self::WoodenPickaxe),
            "StonePickaxe" => Some(Self::StonePickaxe),
            "RawPorkchop" => Some(Self::RawPorkchop),
            "CookedPorkchop" => Some(Self::CookedPorkchop),
            "RawMutton" => Some(Self::RawMutton),
            "RottenFlesh" => Some(Self::RottenFlesh),
            _ => None,
        }
    }

    pub fn from_block(block: BlockId) -> Option<Self> {
        match block {
            BlockId::Air => None,
            BlockId::Grass => Some(Self::Grass),
            BlockId::Dirt => Some(Self::Dirt),
            BlockId::Stone => Some(Self::Stone),
            BlockId::Cobblestone => Some(Self::Cobblestone),
            BlockId::Wood => Some(Self::Wood),
            BlockId::Glass => Some(Self::Glass),
            BlockId::Planks => Some(Self::Planks),
            BlockId::CraftingTable => Some(Self::CraftingTable),
        }
    }
}

#[derive(Copy, Clone, Eq, PartialEq, Debug)]
pub struct ItemStack {
    pub item: ItemId,
    pub count: u8,
}

impl ItemStack {
    #[inline]
    pub const fn new(item: ItemId, count: u8) -> Self {
        Self { item, count }
    }
}
