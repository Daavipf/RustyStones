mod interaction;
mod registry;

pub use interaction::{BlockInteraction, WorkstationKind};
use serde::{Deserialize, Serialize};

use crate::domain::texture_atlas::BlockFace;
use registry::BLOCK_DEFS;

#[repr(u8)]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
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
    CraftingTable = 9,
}

impl BlockId {
    pub const COUNT: usize = 10;
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BlockRenderLayer {
    /// Bloco totalmente sólido e opaco (oculta faces adjacentes de outros blocos opacos).
    Opaque,
    /// Bloco com recorte binário de transparência (`alpha < 0.5` descartado no shader, ex.: folhas).
    Cutout,
}

impl BlockRenderLayer {
    #[inline]
    pub const fn is_opaque(self) -> bool {
        matches!(self, BlockRenderLayer::Opaque)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RotationPolicy {
    None,
    AllFaces,
    TopBottomOnly,
}

impl RotationPolicy {
    #[inline]
    pub const fn supports_face(self, face: BlockFace) -> bool {
        match self {
            RotationPolicy::None => false,
            RotationPolicy::AllFaces => true,
            RotationPolicy::TopBottomOnly => matches!(face, BlockFace::Top | BlockFace::Bottom),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DropRule {
    None,
    SelfBlock,
    Block(BlockId),
}

impl DropRule {
    #[inline]
    pub const fn resolve(self, self_id: BlockId) -> Option<BlockId> {
        match self {
            DropRule::None => None,
            DropRule::SelfBlock => Some(self_id),
            DropRule::Block(id) => Some(id),
        }
    }
}

#[derive(Debug, Clone, Copy)]
pub struct BlockDefinition {
    pub id: BlockId,
    pub name: &'static str,
    pub color: [f32; 3],
    pub solid: bool,
    pub render_layer: BlockRenderLayer,
    pub breakable: bool,
    pub light_opacity: u8,
    pub contact_damage: f32,
    pub damage_interval: f32,
    pub drop_rule: DropRule,
    pub rotation_policy: RotationPolicy,
    pub interaction: BlockInteraction,
}

impl BlockDefinition {
    #[inline]
    pub const fn resolved_drop(&self) -> Option<BlockId> {
        self.drop_rule.resolve(self.id)
    }
}

impl BlockId {
    /// Acesso $O(1)$ sem branching à definição estática completa do bloco.
    #[inline]
    pub const fn def(self) -> &'static BlockDefinition {
        &BLOCK_DEFS[self as usize]
    }

    #[inline]
    pub const fn is_solid(self) -> bool {
        self.def().solid
    }

    #[inline]
    pub const fn render_layer(self) -> BlockRenderLayer {
        self.def().render_layer
    }

    #[inline]
    pub const fn is_opaque(self) -> bool {
        self.light_opacity() >= 15
    }

    #[inline]
    pub const fn light_opacity(self) -> u8 {
        self.def().light_opacity
    }

    #[inline]
    pub const fn is_breakable(self) -> bool {
        self.def().breakable
    }

    #[inline]
    pub const fn drop_block(self) -> Option<BlockId> {
        self.def().resolved_drop()
    }

    #[inline]
    pub const fn interaction(self) -> BlockInteraction {
        self.def().interaction
    }

    #[inline]
    pub const fn color(self) -> [f32; 3] {
        self.def().color
    }

    #[inline]
    pub const fn name(self) -> &'static str {
        self.def().name
    }
}
