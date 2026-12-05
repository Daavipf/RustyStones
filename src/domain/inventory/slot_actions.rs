use super::{Inventory, ItemStack, MAX_STACK, TOTAL_SLOTS};

impl Inventory {
    /// Interação estilo Minecraft ao clicar em um slot com o inventário aberto
    pub fn handle_slot_click(&mut self, index: usize, right_click: bool) {
        if index >= TOTAL_SLOTS {
            return;
        }

        match (self.cursor_stack, self.slots[index]) {
            // Cursor vazio + Slot vazio -> Nada acontece
            (None, None) => {}

            // Cursor vazio + Slot ocupado
            (None, Some(slot_stack)) => self.take_from_slot(index, slot_stack, right_click),

            // Cursor ocupado + Slot vazio
            (Some(cur), None) => self.place_into_empty(index, cur, right_click),

            // Cursor ocupado + Slot ocupado
            (Some(cur), Some(slot_stack)) => {
                self.merge_or_swap(index, cur, slot_stack, right_click)
            }
        }
    }

    fn take_from_slot(&mut self, index: usize, slot_stack: ItemStack, right_click: bool) {
        if right_click {
            // Pega metade (arredondando para cima)
            let take = (slot_stack.count + 1) / 2;
            let remain = slot_stack.count - take;
            self.cursor_stack = Some(ItemStack::new(slot_stack.item, take));
            self.slots[index] = if remain > 0 {
                Some(ItemStack::new(slot_stack.item, remain))
            } else {
                None
            };
        } else {
            // Pega o stack inteiro
            self.cursor_stack = Some(slot_stack);
            self.slots[index] = None;
        }
    }

    fn place_into_empty(&mut self, index: usize, cur: ItemStack, right_click: bool) {
        if right_click {
            // Coloca 1 unidade no slot
            self.slots[index] = Some(ItemStack::new(cur.item, 1));
            self.cursor_stack = if cur.count > 1 {
                Some(ItemStack::new(cur.item, cur.count - 1))
            } else {
                None
            };
        } else {
            // Solta todo o stack no slot
            self.slots[index] = Some(cur);
            self.cursor_stack = None;
        }
    }

    fn merge_or_swap(
        &mut self,
        index: usize,
        cur: ItemStack,
        slot_stack: ItemStack,
        right_click: bool,
    ) {
        if cur.item == slot_stack.item {
            // Mesmo item: empilha respeitando MAX_STACK
            if right_click {
                if slot_stack.count < MAX_STACK {
                    self.slots[index] = Some(ItemStack::new(slot_stack.item, slot_stack.count + 1));
                    self.cursor_stack = if cur.count > 1 {
                        Some(ItemStack::new(cur.item, cur.count - 1))
                    } else {
                        None
                    };
                }
            } else {
                let space = MAX_STACK - slot_stack.count;
                let transfer = cur.count.min(space);
                self.slots[index] =
                    Some(ItemStack::new(slot_stack.item, slot_stack.count + transfer));
                let left = cur.count - transfer;
                self.cursor_stack = if left > 0 {
                    Some(ItemStack::new(cur.item, left))
                } else {
                    None
                };
            }
        } else {
            // Itens diferentes: troca cursor <-> slot
            self.slots[index] = Some(cur);
            self.cursor_stack = Some(slot_stack);
        }
    }
}
