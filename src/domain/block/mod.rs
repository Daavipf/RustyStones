mod interaction;
mod registry;

pub use interaction::{BlockInteraction, WorkstationKind};
use serde::{Deserialize, Serialize};

use crate::domain::texture_atlas::BlockFace;
use registry::BLOCK_DEFS;

/// Multiplicador de tempo de quebra com a mão vazia (ainda não há ferramentas).
/// `tempo_de_quebra = hardness * multiplicador`. Ferramentas futuras passam um
/// multiplicador menor via `BlockId::break_time_with_multiplier`.
pub const HAND_BREAK_MULTIPLIER: f32 = 1.5;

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
    /// Dureza no padrão Minecraft (grama 0.6, pedra 1.5...). `< 0.0` = inquebrável.
    /// Define quanto tempo (em segundos) o jogador precisa manter o botão pressionado.
    pub hardness: f32,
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

    /// Dureza bruta do bloco (`< 0.0` = inquebrável).
    #[inline]
    pub const fn hardness(self) -> f32 {
        self.def().hardness
    }

    /// Tempo (s) para quebrar com a mão vazia. `None` se o bloco for inquebrável.
    #[inline]
    pub fn break_time(self) -> Option<f32> {
        self.break_time_with_multiplier(HAND_BREAK_MULTIPLIER)
    }

    /// Tempo (s) para quebrar com um multiplicador arbitrário (ponto de extensão para ferramentas).
    #[inline]
    pub fn break_time_with_multiplier(self, multiplier: f32) -> Option<f32> {
        let def = self.def();
        if !def.breakable || def.hardness < 0.0 {
            None
        } else {
            Some(def.hardness * multiplier)
        }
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
