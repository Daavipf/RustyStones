pub mod catalog;
mod matcher;
mod recipe;
mod session_state;

pub use catalog::DEFAULT_RECIPES;
pub use recipe::{Ingredient, ItemTag, Recipe, RecipeOutput, RecipePattern};
pub use session_state::CraftingSession;

use crate::domain::inventory::ItemStack;
use crate::domain::workstation::CraftingGridState;
use matcher::{matches_normalized, normalize_grid};

/// Resultado de uma consulta ao livro de receitas para a grade atual.
#[derive(Debug, Clone)]
pub struct CraftMatch<'a> {
    pub recipe: &'a Recipe,
    /// Índices na grade de entrada que devem ter 1 unidade consumida ao coletar o output.
    pub consumed_slots: Vec<usize>,
}

/// Fachada de consulta e execução de crafting desacoplada da UI e da origem dos dados.
#[derive(Debug, Clone)]
pub struct RecipeBook<'a> {
    recipes: &'a [Recipe],
}

impl Default for RecipeBook<'static> {
    fn default() -> Self {
        Self::new(DEFAULT_RECIPES)
    }
}

impl<'a> RecipeBook<'a> {
    pub const fn new(recipes: &'a [Recipe]) -> Self {
        Self { recipes }
    }

    #[inline]
    pub const fn recipes(&self) -> &'a [Recipe] {
        self.recipes
    }

    /// Encontra a primeira receita compatível com a grade `(grid_width, grid_height)` e seus slots.
    pub fn find_match(
        &self,
        grid_width: usize,
        grid_height: usize,
        slots: &[Option<ItemStack>],
    ) -> Option<CraftMatch<'a>> {
        let norm = normalize_grid(grid_width, grid_height, slots)?;

        for recipe in self.recipes {
            if matches_normalized(recipe, grid_width, grid_height, &norm) {
                return Some(CraftMatch {
                    recipe,
                    consumed_slots: norm.source_indices,
                });
            }
        }

        None
    }

    /// Recalcula e sincroniza `grid.output_slot` de acordo com os ingredientes atualmente na grade.
    pub fn sync_grid_output(&self, grid: &mut CraftingGridState) {
        grid.output_slot = self
            .find_match(grid.width, grid.height, &grid.input_slots)
            .map(|m| ItemStack::new(m.recipe.output.item, m.recipe.output.count));
    }

    /// Consome 1 unidade de cada slot ativo usado pela receita e retorna o `ItemStack` produzido.
    pub fn craft_once(&self, grid: &mut CraftingGridState) -> Option<ItemStack> {
        let matched = self.find_match(grid.width, grid.height, &grid.input_slots)?;
        let produced = ItemStack::new(matched.recipe.output.item, matched.recipe.output.count);

        for idx in matched.consumed_slots {
            if let Some(stack) = &mut grid.input_slots[idx] {
                if stack.count > 1 {
                    stack.count -= 1;
                } else {
                    grid.input_slots[idx] = None;
                }
            }
        }

        self.sync_grid_output(grid);
        Some(produced)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::block::BlockId;
    use crate::domain::inventory::ItemId;
    use crate::domain::workstation::WorkstationKind;

    #[test]
    fn crafting_table_matches_in_2x2_inventory() {
        let book = RecipeBook::default();
        let mut grid = CraftingGridState::from_spec(WorkstationKind::PlayerInventory2x2.spec());
        let wood = Some(ItemStack::new(ItemId::Block(BlockId::Wood), 2));

        grid.input_slots = vec![wood, wood, wood, wood];
        book.sync_grid_output(&mut grid);

        let out = grid
            .output_slot
            .expect("Deveria gerar Crafting Table no 2x2");
        assert_eq!(out.item, ItemId::Block(BlockId::CraftingTable));
        assert_eq!(out.count, 1);
    }

    #[test]
    fn crafting_table_matches_in_all_four_quadrants_of_3x3() {
        let book = RecipeBook::default();
        let wood = Some(ItemStack::new(ItemId::Block(BlockId::Wood), 1));

        // Os 4 deslocamentos possíveis de uma receita 2x2 dentro de uma grade 3x3
        let offsets = [(0, 0), (1, 0), (0, 1), (1, 1)];

        for (ox, oy) in offsets {
            let mut grid = CraftingGridState::from_spec(WorkstationKind::CraftingTable3x3.spec());
            for dy in 0..2 {
                for dx in 0..2 {
                    let idx = (oy + dy) * 3 + (ox + dx);
                    grid.input_slots[idx] = wood;
                }
            }

            book.sync_grid_output(&mut grid);
            let out = grid
                .output_slot
                .expect("Deveria casar em qualquer quadrante 3x3");
            assert_eq!(out.item, ItemId::Block(BlockId::CraftingTable));
        }
    }

    #[test]
    fn recipe_requiring_3x3_is_rejected_in_2x2() {
        const PATTERN_3X3: [Option<Ingredient>; 9] = [Some(Ingredient::block(BlockId::Stone)); 9];
        const CUSTOM_RECIPES: &[Recipe] = &[Recipe {
            id: "compressed_stone",
            min_grid: (3, 3),
            pattern: RecipePattern::Shaped {
                width: 3,
                height: 3,
                grid: &PATTERN_3X3,
            },
            output: RecipeOutput::block(BlockId::Bedrock, 1),
        }];

        let book = RecipeBook::new(CUSTOM_RECIPES);
        let mut grid_2x2 = CraftingGridState::from_spec(WorkstationKind::PlayerInventory2x2.spec());
        grid_2x2.input_slots = vec![Some(ItemStack::new(ItemId::Block(BlockId::Stone), 1)); 4];

        assert!(book.find_match(2, 2, &grid_2x2.input_slots).is_none());
    }
}
