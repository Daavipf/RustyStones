use crate::domain::inventory::ItemStack;

use super::{Ingredient, Recipe, RecipePattern};

/// Submatriz ativa recortada (bounding-box trim) a partir da grade de entrada do jogador.
#[derive(Debug, Clone)]
pub(super) struct NormalizedGrid {
    pub width: usize,
    pub height: usize,
    /// Itens ativos recortados em ordem row-major (`width * height`).
    pub cells: Vec<Option<ItemStack>>,
    /// Índices originais na grade de entrada correspondentes a cada célula não vazia,
    /// usados para consumir exatamente 1 unidade por ingrediente ao concluir o craft.
    pub source_indices: Vec<usize>,
}

/// Recorta todas as linhas e colunas vazias ao redor dos itens ativos da grade `(grid_width x grid_height)`.
/// Retorna `None` se a grade estiver completamente vazia.
pub(super) fn normalize_grid(
    grid_width: usize,
    grid_height: usize,
    slots: &[Option<ItemStack>],
) -> Option<NormalizedGrid> {
    if grid_width == 0 || grid_height == 0 || slots.len() < grid_width * grid_height {
        return None;
    }

    let mut min_x = grid_width;
    let mut max_x = 0usize;
    let mut min_y = grid_height;
    let mut max_y = 0usize;
    let mut any_item = false;

    for y in 0..grid_height {
        for x in 0..grid_width {
            let idx = y * grid_width + x;
            if slots[idx].is_some() {
                any_item = true;
                min_x = min_x.min(x);
                max_x = max_x.max(x);
                min_y = min_y.min(y);
                max_y = max_y.max(y);
            }
        }
    }

    if !any_item {
        return None;
    }

    let norm_w = max_x - min_x + 1;
    let norm_h = max_y - min_y + 1;
    let mut cells = Vec::with_capacity(norm_w * norm_h);
    let mut source_indices = Vec::new();

    for y in min_y..=max_y {
        for x in min_x..=max_x {
            let orig_idx = y * grid_width + x;
            let stack = slots[orig_idx];
            if stack.is_some() {
                source_indices.push(orig_idx);
            }
            cells.push(stack);
        }
    }

    Some(NormalizedGrid {
        width: norm_w,
        height: norm_h,
        cells,
        source_indices,
    })
}

/// Verifica se uma `Recipe` casa exatamente com a grade normalizada.
pub(super) fn matches_normalized(
    recipe: &Recipe,
    grid_width: usize,
    grid_height: usize,
    norm: &NormalizedGrid,
) -> bool {
    if !recipe.fits_in_grid(grid_width, grid_height) {
        return false;
    }

    match recipe.pattern {
        RecipePattern::Shaped {
            width,
            height,
            grid,
        } => {
            if norm.width != width || norm.height != height || grid.len() != width * height {
                return false;
            }

            norm.cells
                .iter()
                .zip(grid.iter())
                .all(|(slot, expected)| match (slot, expected) {
                    (Some(stack), Some(ing)) => ing.matches(stack.item),
                    (None, None) => true,
                    _ => false,
                })
        }
        RecipePattern::Shapeless { ingredients } => {
            if norm.source_indices.len() != ingredients.len() {
                return false;
            }

            // Casamento bipartido guloso/backtracking simples para até 9 slots
            let mut used = [false; 9];
            let active_items: Vec<_> = norm
                .cells
                .iter()
                .filter_map(|s| s.map(|st| st.item))
                .collect();

            if active_items.len() > used.len() {
                return false;
            }

            match_shapeless_recursive(ingredients, &active_items, &mut used)
        }
    }
}

fn match_shapeless_recursive(
    remaining_ings: &[Ingredient],
    items: &[crate::domain::inventory::ItemId],
    used: &mut [bool; 9],
) -> bool {
    let Some((first_ing, rest)) = remaining_ings.split_first() else {
        return true;
    };

    for (idx, &item) in items.iter().enumerate() {
        if !used[idx] && first_ing.matches(item) {
            used[idx] = true;
            if match_shapeless_recursive(rest, items, used) {
                return true;
            }
            used[idx] = false;
        }
    }

    false
}
