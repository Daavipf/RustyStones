use super::{Inventory, ItemStack, MAX_STACK, TOTAL_SLOTS};

/// Aplica a interação padrão estilo Minecraft entre `cursor_stack` e um slot alvo `&mut Option<ItemStack>`.
pub fn apply_slot_click(
    cursor_stack: &mut Option<ItemStack>,
    target_slot: &mut Option<ItemStack>,
    right_click: bool,
) -> bool {
    match (*cursor_stack, *target_slot) {
        // Cursor vazio + Slot vazio -> Nada acontece
        (None, None) => false,

        // Cursor vazio + Slot ocupado
        (None, Some(slot_stack)) => {
            if right_click {
                // Pega metade (arredondando para cima)
                let take = (slot_stack.count + 1) / 2;
                let remain = slot_stack.count - take;
                *cursor_stack = Some(ItemStack::new(slot_stack.item, take));
                *target_slot = if remain > 0 {
                    Some(ItemStack::new(slot_stack.item, remain))
                } else {
                    None
                };
            } else {
                // Pega o stack inteiro
                *cursor_stack = Some(slot_stack);
                *target_slot = None;
            }
            true
        }

        // Cursor ocupado + Slot vazio
        (Some(cur), None) => {
            if right_click {
                // Coloca 1 unidade no slot
                *target_slot = Some(ItemStack::new(cur.item, 1));
                *cursor_stack = if cur.count > 1 {
                    Some(ItemStack::new(cur.item, cur.count - 1))
                } else {
                    None
                };
            } else {
                // Solta todo o stack no slot
                *target_slot = Some(cur);
                *cursor_stack = None;
            }
            true
        }

        // Cursor ocupado + Slot ocupado
        (Some(cur), Some(slot_stack)) => {
            if cur.item == slot_stack.item {
                // Mesmo item: empilha respeitando MAX_STACK
                if right_click {
                    if slot_stack.count < MAX_STACK {
                        *target_slot = Some(ItemStack::new(slot_stack.item, slot_stack.count + 1));
                        *cursor_stack = if cur.count > 1 {
                            Some(ItemStack::new(cur.item, cur.count - 1))
                        } else {
                            None
                        };
                        true
                    } else {
                        false
                    }
                } else {
                    let space = MAX_STACK - slot_stack.count;
                    if space == 0 {
                        return false;
                    }
                    let transfer = cur.count.min(space);
                    *target_slot =
                        Some(ItemStack::new(slot_stack.item, slot_stack.count + transfer));
                    let left = cur.count - transfer;
                    *cursor_stack = if left > 0 {
                        Some(ItemStack::new(cur.item, left))
                    } else {
                        None
                    };
                    true
                }
            } else {
                // Itens diferentes: troca cursor <-> slot
                *target_slot = Some(cur);
                *cursor_stack = Some(slot_stack);
                true
            }
        }
    }
}

impl Inventory {
    /// Interação estilo Minecraft ao clicar em um slot com o inventário aberto
    pub fn handle_slot_click(&mut self, index: usize, right_click: bool) {
        if index >= TOTAL_SLOTS {
            return;
        }
        apply_slot_click(&mut self.cursor_stack, &mut self.slots[index], right_click);
    }
}
