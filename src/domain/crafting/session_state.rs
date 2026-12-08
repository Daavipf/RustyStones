use crate::domain::inventory::{apply_slot_click, ItemStack, MAX_STACK};
use crate::domain::workstation::WorkstationKind;

use super::RecipeBook;

/// Estado transiente da grade de crafting enquanto uma UI de inventário ou bancada está aberta.
/// Não polui os 36 slots persistentes de `Inventory`.
#[derive(Debug, Clone)]
pub struct CraftingSession {
    pub station: WorkstationKind,
    pub input_slots: Vec<Option<ItemStack>>,
    pub output_slot: Option<ItemStack>,
}

impl Default for CraftingSession {
    fn default() -> Self {
        Self::new(WorkstationKind::PlayerInventory2x2)
    }
}

impl CraftingSession {
    /// Cria uma nova sessão de crafting dimensionada pela especificação da `WorkstationKind`.
    pub fn new(station: WorkstationKind) -> Self {
        let (width, height) = station.spec().input_dims;
        Self {
            station,
            input_slots: vec![None; width * height],
            output_slot: None,
        }
    }

    #[inline]
    pub fn grid_dims(&self) -> (usize, usize) {
        self.station.spec().input_dims
    }

    /// Recalcula `output_slot` reativamente com base nos itens atuais de `input_slots`.
    pub fn recalculate_output(&mut self, recipe_book: &RecipeBook<'_>) {
        let (width, height) = self.grid_dims();
        self.output_slot = recipe_book
            .find_match(width, height, &self.input_slots)
            .map(|matched| {
                let out = matched.recipe.output();
                ItemStack::new(out.item, out.count)
            });
    }

    /// Interação de clique em um slot da grade de entrada (`0..input_slots.len()`).
    /// Reutiliza `apply_slot_click` e recalcula o resultado sempre que houver alteração.
    pub fn handle_input_click(
        &mut self,
        index: usize,
        right_click: bool,
        cursor_stack: &mut Option<ItemStack>,
        recipe_book: &RecipeBook<'_>,
    ) {
        let Some(target_slot) = self.input_slots.get_mut(index) else {
            return;
        };

        if apply_slot_click(cursor_stack, target_slot, right_click) {
            self.recalculate_output(recipe_book);
        }
    }

    /// Interação de clique no slot de saída (`output_slot`).
    /// Coleta o resultado para `cursor_stack` caso esteja vazio ou seja compatível com empilhamento,
    /// consome 1 unidade de cada ingrediente utilizado e recalcula imediatamente `output_slot`.
    pub fn handle_output_click(
        &mut self,
        cursor_stack: &mut Option<ItemStack>,
        recipe_book: &RecipeBook<'_>,
    ) -> bool {
        let Some(out) = self.output_slot else {
            return false;
        };

        // Verifica se cursor_stack pode receber o stack produzido
        let can_collect = match *cursor_stack {
            None => true,
            Some(cur) => {
                cur.item == out.item && (cur.count as u16 + out.count as u16) <= (MAX_STACK as u16)
            }
        };

        if !can_collect {
            return false;
        }

        let (width, height) = self.grid_dims();
        let Some(matched) = recipe_book.find_match(width, height, &self.input_slots) else {
            self.output_slot = None;
            return false;
        };

        // Consome 1 unidade de cada slot não-vazio participante da receita
        for idx in matched.consumed_slots {
            if let Some(stack) = &mut self.input_slots[idx] {
                if stack.count > 1 {
                    stack.count -= 1;
                } else {
                    self.input_slots[idx] = None;
                }
            }
        }

        // Transfere o resultado fabricado para o cursor
        *cursor_stack = match *cursor_stack {
            None => Some(out),
            Some(cur) => Some(ItemStack::new(cur.item, cur.count + out.count)),
        };

        // Recalcula imediatamente para permitir cliques sucessivos em lote
        self.recalculate_output(recipe_book);
        true
    }

    /// Remove e retorna todos os itens remanescentes na grade de entrada.
    pub fn drain_inputs(&mut self) -> Vec<ItemStack> {
        let mut drained = Vec::new();
        for slot in &mut self.input_slots {
            if let Some(stack) = slot.take() {
                drained.push(stack);
            }
        }
        self.output_slot = None;
        drained
    }
}
