use super::item::{ItemId, ItemStack};

pub const HOTBAR_SIZE: usize = 9;
pub const BACKPACK_SIZE: usize = 27;
pub const INVENTORY_SIZE: usize = HOTBAR_SIZE + BACKPACK_SIZE; // 36 slots (0..9 = hotbar, 9..36 = mochila)
pub const CRAFT_GRID_MAX: usize = 9; // até 3x3

#[derive(Copy, Clone, Eq, PartialEq, Debug)]
pub enum CraftingMode {
    Closed,
    Inventory2x2,
    CraftingTable3x3,
}

impl CraftingMode {
    #[inline]
    pub fn is_open(self) -> bool {
        self != Self::Closed
    }

    #[inline]
    pub fn grid_dim(self) -> usize {
        match self {
            Self::Closed => 0,
            Self::Inventory2x2 => 2,
            Self::CraftingTable3x3 => 3,
        }
    }
}

#[derive(Clone, Debug)]
pub struct PlayerInventory {
    /// Slots 0..9 = Hotbar; Slots 9..36 = Mochila.
    pub slots: [Option<ItemStack>; INVENTORY_SIZE],
    pub selected_hotbar: usize,
    pub cursor: Option<ItemStack>,
    pub mode: CraftingMode,
    /// Grade de crafting armazenada em row-major (até 3x3).
    pub craft_grid: [Option<ItemStack>; CRAFT_GRID_MAX],
    pub craft_output: Option<ItemStack>,
}

impl Default for PlayerInventory {
    fn default() -> Self {
        let mut slots = [None; INVENTORY_SIZE];
        // Itens iniciais para testar colocação, quebra, drops e crafting imediatamente
        slots[0] = Some(ItemStack::new(ItemId::Wood, 8));
        slots[1] = Some(ItemStack::new(ItemId::Cobblestone, 16));
        slots[2] = Some(ItemStack::new(ItemId::Dirt, 16));
        slots[3] = Some(ItemStack::new(ItemId::Glass, 8));

        Self {
            slots,
            selected_hotbar: 0,
            cursor: None,
            mode: CraftingMode::Closed,
            craft_grid: [None; CRAFT_GRID_MAX],
            craft_output: None,
        }
    }
}

impl PlayerInventory {
    #[inline]
    pub fn held_stack(&self) -> Option<ItemStack> {
        self.slots[self.selected_hotbar]
    }

    pub fn consume_held_one(&mut self) -> bool {
        if let Some(stack) = &mut self.slots[self.selected_hotbar] {
            if stack.count > 1 {
                stack.count -= 1;
            } else {
                self.slots[self.selected_hotbar] = None;
            }
            return true;
        }
        false
    }

    /// Insere itens empilhando primeiro em slots compatíveis e depois em slots vazios.
    /// Retorna a quantidade restante que não coube.
    pub fn try_add_item(&mut self, item: ItemId, mut count: u8) -> u8 {
        let max_stack = item.def().max_stack;

        // 1. Empilha em slots existentes da hotbar + mochila
        for slot in &mut self.slots {
            if count == 0 {
                break;
            }
            if let Some(existing) = slot {
                if existing.item == item && existing.count < max_stack {
                    let space = max_stack - existing.count;
                    let transfer = count.min(space);
                    existing.count += transfer;
                    count -= transfer;
                }
            }
        }

        // 2. Preenche slots vazios
        for slot in &mut self.slots {
            if count == 0 {
                break;
            }
            if slot.is_none() {
                let transfer = count.min(max_stack);
                *slot = Some(ItemStack::new(item, transfer));
                count -= transfer;
            }
        }

        count
    }

    /// Ao fechar a janela de inventário/bancada, devolve itens da grade e do cursor para o inventário.
    /// Retorna itens que eventualmente não couberam para serem dropados no mundo.
    pub fn close_and_return_items(&mut self) -> Vec<ItemStack> {
        let mut overflow = Vec::new();

        for i in 0..CRAFT_GRID_MAX {
            if let Some(stack) = self.craft_grid[i].take() {
                let rem = self.try_add_item(stack.item, stack.count);
                if rem > 0 {
                    overflow.push(ItemStack::new(stack.item, rem));
                }
            }
        }

        if let Some(stack) = self.cursor.take() {
            let rem = self.try_add_item(stack.item, stack.count);
            if rem > 0 {
                overflow.push(ItemStack::new(stack.item, rem));
            }
        }

        self.craft_output = None;
        self.mode = CraftingMode::Closed;
        overflow
    }

    /// Interação padrão de clique esquerdo (pegar/soltar/empilhar/trocar) em um slot comum.
    pub fn left_click_slot(cursor: &mut Option<ItemStack>, slot: &mut Option<ItemStack>) {
        match (*cursor, *slot) {
            (None, Some(s)) => {
                *cursor = Some(s);
                *slot = None;
            }
            (Some(c), None) => {
                *slot = Some(c);
                *cursor = None;
            }
            (Some(mut c), Some(mut s)) => {
                if c.item == s.item {
                    let max_stack = s.item.def().max_stack;
                    let space = max_stack.saturating_sub(s.count);
                    let transfer = c.count.min(space);
                    s.count += transfer;
                    c.count -= transfer;
                    *slot = Some(s);
                    *cursor = if c.count > 0 { Some(c) } else { None };
                } else {
                    *slot = Some(c);
                    *cursor = Some(s);
                }
            }
            (None, None) => {}
        }
    }

    /// Interação padrão de clique direito (dividir pela metade ou depositar 1 unidade).
    pub fn right_click_slot(cursor: &mut Option<ItemStack>, slot: &mut Option<ItemStack>) {
        match (*cursor, *slot) {
            (None, Some(mut s)) => {
                let take = s.count.div_ceil(2);
                s.count -= take;
                *cursor = Some(ItemStack::new(s.item, take));
                *slot = if s.count > 0 { Some(s) } else { None };
            }
            (Some(mut c), None) => {
                *slot = Some(ItemStack::new(c.item, 1));
                c.count -= 1;
                *cursor = if c.count > 0 { Some(c) } else { None };
            }
            (Some(mut c), Some(mut s)) => {
                let max_stack = s.item.def().max_stack;
                if c.item == s.item && s.count < max_stack {
                    s.count += 1;
                    c.count -= 1;
                    *slot = Some(s);
                    *cursor = if c.count > 0 { Some(c) } else { None };
                }
            }
            (None, None) => {}
        }
    }
}
