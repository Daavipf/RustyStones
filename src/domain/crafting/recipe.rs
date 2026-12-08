use crate::domain::block::BlockId;
use crate::domain::inventory::{FoodType, ItemId, ItemKind, ItemStack};
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum CraftingRecipe {
    Shaped {
        id: String,
        width: usize,
        height: usize,
        pattern: Vec<Option<ItemKind>>,
        output: ItemStack,
    },
    Shapeless {
        id: String,
        ingredients: Vec<ItemKind>,
        output: ItemStack,
    },
}

impl CraftingRecipe {
    #[inline]
    pub fn output(&self) -> ItemStack {
        match self {
            CraftingRecipe::Shaped { output, .. } | CraftingRecipe::Shapeless { output, .. } => {
                *output
            }
        }
    }

    #[inline]
    pub fn fits_in_grid(&self, grid_width: usize, grid_height: usize) -> bool {
        match self {
            CraftingRecipe::Shaped { width, height, .. } => {
                grid_width >= *width && grid_height >= *height
            }
            CraftingRecipe::Shapeless { ingredients, .. } => {
                grid_width * grid_height >= ingredients.len()
            }
        }
    }
}

/// Grupos semânticos de itens (ponto de extensão para tags como `Planks`, `Logs`, `Stone`, etc.).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ItemTag {
    Logs,
}

impl ItemTag {
    #[inline]
    pub const fn matches(self, item: ItemId) -> bool {
        match self {
            ItemTag::Logs => matches!(item, ItemId::Block(BlockId::Wood)),
        }
    }
}

/// Especificação de um ingrediente aceito em um slot da receita.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Ingredient {
    Exact(ItemId),
    Tag(ItemTag),
}

impl Ingredient {
    #[inline]
    pub const fn block(block: BlockId) -> Self {
        Self::Exact(ItemId::Block(block))
    }

    #[inline]
    pub const fn food(food: FoodType) -> Self {
        Self::Exact(ItemId::Food(food))
    }

    #[inline]
    pub const fn matches(self, item: ItemId) -> bool {
        match self {
            Ingredient::Exact(expected) => {
                // Comparação const-friendly entre variantes de ItemId
                match (expected, item) {
                    (ItemId::Block(a), ItemId::Block(b)) => (a as u8) == (b as u8),
                    (ItemId::Food(a), ItemId::Food(b)) => (a as u8) == (b as u8),
                    _ => false,
                }
            }
            Ingredient::Tag(tag) => tag.matches(item),
        }
    }
}

/// Resultado produzido pela receita ao ser sintetizada.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RecipeOutput {
    pub item: ItemId,
    pub count: u8,
}

impl RecipeOutput {
    #[inline]
    pub const fn new(item: ItemId, count: u8) -> Self {
        Self { item, count }
    }

    #[inline]
    pub const fn block(block: BlockId, count: u8) -> Self {
        Self {
            item: ItemId::Block(block),
            count,
        }
    }
}

/// Padrão espacial ou por contagem da receita.
/// Usa slices estáticos (`&'static [...]`) para zero alocações no catálogo embutido,
/// mantendo total compatibilidade com desserialização externa futura (ex.: JSON/RON -> `Box`/`Vec` ou leak controlado).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RecipePattern {
    /// Receita com formato relativo fixo (ex.: 2x2 da Crafting Table, 3x3 de ferramentas).
    /// `grid` tem comprimento `width * height` em ordem row-major (`y * width + x`).
    Shaped {
        width: usize,
        height: usize,
        grid: &'static [Option<Ingredient>],
    },
    /// Receita independente da posição dos ingredientes na grade.
    Shapeless { ingredients: &'static [Ingredient] },
}

/// Definição declarativa completa de uma receita de crafting.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Recipe {
    pub id: &'static str,
    /// Dimensão mínima `(largura, altura)` exigida pela estação de trabalho.
    /// Ex.: `(1, 1)` ou `(2, 2)` funcionam no inventário 2x2 e na bancada 3x3;
    /// `(3, 3)` exige uma estação de pelo menos 3x3.
    pub min_grid: (u8, u8),
    pub pattern: RecipePattern,
    pub output: RecipeOutput,
}

impl Recipe {
    /// Verifica se uma grade de dimensões `(grid_width, grid_height)` comporta esta receita.
    #[inline]
    pub const fn fits_in_grid(&self, grid_width: usize, grid_height: usize) -> bool {
        grid_width >= self.min_grid.0 as usize && grid_height >= self.min_grid.1 as usize
    }
}
