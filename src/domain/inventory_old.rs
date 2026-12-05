/*use super::block::BlockId;

pub const MAX_STACK: u8 = 64;
pub const HOTBAR_SLOTS: usize = 9;
pub const TOTAL_SLOTS: usize = 36; // 0..9 = Hotbar, 9..36 = Inventário Interno (3x9)

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ItemCategory {
    Block,
    Food,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum FoodType {
    Apple,
    CookedBeef,
}

impl FoodType {
    #[inline]
    pub fn name(self) -> &'static str {
        match self {
            FoodType::Apple => "Maca",
            FoodType::CookedBeef => "Carne Assada",
        }
    }

    #[inline]
    pub fn hunger_restore(self) -> f32 {
        match self {
            FoodType::Apple => 4.0,      // 2 pernis
            FoodType::CookedBeef => 8.0, // 4 pernis
        }
    }

    #[inline]
    pub fn saturation_restore(self) -> f32 {
        match self {
            FoodType::Apple => 2.4,
            FoodType::CookedBeef => 12.8,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ItemId {
    Block(BlockId),
    Food(FoodType),
}

impl ItemId {
    #[inline]
    pub fn category(self) -> ItemCategory {
        match self {
            ItemId::Block(_) => ItemCategory::Block,
            ItemId::Food(_) => ItemCategory::Food,
        }
    }

    #[inline]
    pub fn as_block(self) -> Option<BlockId> {
        match self {
            ItemId::Block(b) => Some(b),
            _ => None,
        }
    }

    #[inline]
    pub fn as_food(self) -> Option<FoodType> {
        match self {
            ItemId::Food(f) => Some(f),
            _ => None,
        }
    }

    #[inline]
    pub fn name(self) -> &'static str {
        match self {
            ItemId::Block(b) => b.name(),
            ItemId::Food(f) => f.name(),
        }
    }

    #[inline]
    pub fn attack_damage(self) -> f32 {
        match self {
            ItemId::Block(BlockId::Cactus) => 3.0, // Bônus espinhoso ao bater segurando cacto
            ItemId::Block(_) => 2.0,
            ItemId::Food(_) => 1.5,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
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

    /// Interação estilo Minecraft ao clicar em um slot com o inventário aberto
    pub fn handle_slot_click(&mut self, index: usize, right_click: bool) {
        if index >= TOTAL_SLOTS {
            return;
        }

        match (self.cursor_stack, self.slots[index]) {
            // Cursor vazio + Slot vazio -> Nada acontece
            (None, None) => {}

            // Cursor vazio + Slot ocupado
            (None, Some(slot_stack)) => {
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

            // Cursor ocupado + Slot vazio
            (Some(cur), None) => {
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

            // Cursor ocupado + Slot ocupado
            (Some(cur), Some(slot_stack)) => {
                if cur.item == slot_stack.item {
                    // Mesmo item: empilha respeitando MAX_STACK
                    if right_click {
                        if slot_stack.count < MAX_STACK {
                            self.slots[index] =
                                Some(ItemStack::new(slot_stack.item, slot_stack.count + 1));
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
    }

    #[inline]
    pub fn held_attack_damage(&self) -> f32 {
        self.selected_stack()
            .map(|s| s.item.attack_damage())
            .unwrap_or(1.5) // Dano base com a mão vazia
    }
}
*/
