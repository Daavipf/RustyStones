use serde::{Deserialize, Serialize};
mod items;
mod slot_actions;

pub use items::ItemId as ItemKind;
pub use items::{FoodType, ItemCategory, ItemId};
pub use slot_actions::apply_slot_click;

pub const MAX_STACK: u8 = 64;
pub const HOTBAR_SLOTS: usize = 9;
pub const TOTAL_SLOTS: usize = 36; // 0..9 = Hotbar, 9..36 = Inventário Interno (3x9)

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct ItemStack {
    pub item: ItemId,
    pub count: u8,
}

impl ItemStack {
    pub fn new(item: ItemId, count: u8) -> Self {
        Self {
            item,
            count: count.clamp(1, MAX_STACK),
        }
    }
}

pub struct Inventory {
    pub slots: [Option<ItemStack>; TOTAL_SLOTS],
    pub selected_hotbar: usize,
    pub cursor_stack: Option<ItemStack>,
}

impl Inventory {
    pub fn new() -> Self {
        Self {
            slots: [None; TOTAL_SLOTS],
            selected_hotbar: 0,
            cursor_stack: None,
        }
    }

    #[inline]
    pub fn hotbar_slice(&self) -> &[Option<ItemStack>] {
        &self.slots[0..HOTBAR_SLOTS]
    }

    #[inline]
    pub fn selected_stack(&self) -> Option<ItemStack> {
        self.slots[self.selected_hotbar]
    }

    /// Consome 1 unidade do slot ativo na hotbar (ex: ao colocar um bloco)
    pub fn consume_selected_one(&mut self) -> Option<ItemId> {
        let slot = &mut self.slots[self.selected_hotbar];
        if let Some(stack) = slot {
            let item = stack.item;
            if stack.count > 1 {
                stack.count -= 1;
            } else {
                *slot = None;
            }
            Some(item)
        } else {
            None
        }
    }

    /// Tenta adicionar um stack ao inventário. Retorna a quantidade que NÃO coube (0 = tudo coletado).
    pub fn add_item(&mut self, item: ItemId, mut amount: u8) -> u8 {
        if amount == 0 {
            return 0;
        }

        // 1. Primeiro tenta empilhar em slots que já contêm o mesmo item
        for slot in &mut self.slots {
            if let Some(stack) = slot {
                if stack.item == item && stack.count < MAX_STACK {
                    let space = MAX_STACK - stack.count;
                    let transfer = amount.min(space);
                    stack.count += transfer;
                    amount -= transfer;
                    if amount == 0 {
                        return 0;
                    }
                }
            }
        }

        // 2. Depois preenche slots vazios (0..9 hotbar primeiro, depois 9..36 interno)
        for slot in &mut self.slots {
            if slot.is_none() {
                let transfer = amount.min(MAX_STACK);
                *slot = Some(ItemStack::new(item, transfer));
                amount -= transfer;
                if amount == 0 {
                    return 0;
                }
            }
        }

        amount
    }

    #[inline]
    pub fn held_attack_damage(&self) -> f32 {
        self.selected_stack()
            .map(|s| s.item.attack_damage())
            .unwrap_or(1.5) // Dano base com a mão vazia
    }
}
