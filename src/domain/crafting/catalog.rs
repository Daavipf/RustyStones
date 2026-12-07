use crate::domain::block::BlockId;
use crate::domain::inventory::FoodType;

use super::{Ingredient, ItemTag, Recipe, RecipeOutput, RecipePattern};

const WOOD: Option<Ingredient> = Some(Ingredient::Tag(ItemTag::Logs));

const CRAFTING_TABLE_PATTERN: [Option<Ingredient>; 4] = [WOOD, WOOD, WOOD, WOOD];

const SAND_FROM_DIRT_INGREDIENTS: [Ingredient; 2] = [
    Ingredient::block(BlockId::Dirt),
    Ingredient::block(BlockId::Stone),
];

const APPLE_BUNDLE_INGREDIENTS: [Ingredient; 2] = [
    Ingredient::block(BlockId::Leaves),
    Ingredient::food(FoodType::Apple),
];

/// Catálogo padrão embutido orientado a dados.
/// Novas receitas ou arquivos externos (JSON/RON) apenas fornecem uma fatia `&[Recipe]`
/// sem qualquer alteração no matcher ou na UI.
pub const DEFAULT_RECIPES: &[Recipe] = &[
    // Crafting Table (2x2 de Madeira) -> funciona tanto no inventário 2x2 quanto na bancada 3x3
    Recipe {
        id: "crafting_table",
        min_grid: (2, 2),
        pattern: RecipePattern::Shaped {
            width: 2,
            height: 2,
            grid: &CRAFTING_TABLE_PATTERN,
        },
        output: RecipeOutput::block(BlockId::CraftingTable, 1),
    },
    // Receita shapeless 1x2 para síntese de Areia (Terra + Pedra em qualquer posição)
    Recipe {
        id: "sand_mix",
        min_grid: (1, 1),
        pattern: RecipePattern::Shapeless {
            ingredients: &SAND_FROM_DIRT_INGREDIENTS,
        },
        output: RecipeOutput::block(BlockId::Sand, 2),
    },
    // Receita shapeless de multiplicação orgânica (Folhas + Maçã -> 2 Maçãs)
    Recipe {
        id: "apple_harvest",
        min_grid: (1, 1),
        pattern: RecipePattern::Shapeless {
            ingredients: &APPLE_BUNDLE_INGREDIENTS,
        },
        output: RecipeOutput::new(crate::domain::inventory::ItemId::Food(FoodType::Apple), 2),
    },
];
