use crate::domain::inventory::{ItemStack, MAX_STACK};

use super::{WorkstationBehavior, WorkstationKind, WorkstationSpec};

/// Estratégia/Fábrica para estações baseadas em grade de entrada (2x2, 3x3, etc.).
#[derive(Debug, Clone, Copy)]
pub struct GridCraftingStation {
    spec: WorkstationSpec,
}

impl GridCraftingStation {
    pub const fn new(
        kind: WorkstationKind,
        title: &'static str,
        width: usize,
        height: usize,
    ) -> Self {
        Self {
            spec: WorkstationSpec {
                kind,
                title,
                input_dims: (width, height),
                has_output_slot: true,
            },
        }
    }

    pub const fn player_inventory() -> Self {
        Self::new(WorkstationKind::PlayerInventory2x2, "INVENTARIO", 2, 2)
    }

    pub const fn crafting_table() -> Self {
        Self::new(
            WorkstationKind::CraftingTable3x3,
            "BANCADA DE TRABALHO",
            3,
            3,
        )
    }

    #[inline]
    pub const fn spec(&self) -> WorkstationSpec {
        self.spec
    }
}

impl WorkstationBehavior for GridCraftingStation {
    #[inline]
    fn spec(&self) -> WorkstationSpec {
        self.spec
    }
}

/// Estado mutável compartilhado por estações de crafting baseadas em grade.
/// Usa `Vec` limitado a no máximo 9 slots (ou `width * height`) para suportar
/// qualquer dimensão sem tipos genéricos propagados para `WorldSession` ou UI.
#[derive(Debug, Clone)]
pub struct CraftingGridState {
    pub kind: WorkstationKind,
    pub width: usize,
    pub height: usize,
    pub input_slots: Vec<Option<ItemStack>>,
    pub output_slot: Option<ItemStack>,
}

impl CraftingGridState {
    pub fn from_spec(spec: WorkstationSpec) -> Self {
        let (width, height) = spec.input_dims;
        Self {
            kind: spec.kind,
            width,
            height,
            input_slots: vec![None; width * height],
            output_slot: None,
        }
    }

    #[inline]
    pub fn input_count(&self) -> usize {
        self.input_slots.len()
    }

    #[inline]
    pub fn get_input(&self, index: usize) -> Option<ItemStack> {
        self.input_slots.get(index).copied().flatten()
    }

    /// Interação de clique em um slot da grade de entrada (espelha `Inventory::handle_slot_click`).
    pub fn handle_input_click(
        &mut self,
        index: usize,
        right_click: bool,
        cursor_stack: &mut Option<ItemStack>,
    ) -> bool {
        if index >= self.input_slots.len() {
            return false;
        }

        match (*cursor_stack, self.input_slots[index]) {
            (None, None) => return false,
            (None, Some(slot_stack)) => {
                if right_click {
                    let take = (slot_stack.count + 1) / 2;
                    let remain = slot_stack.count - take;
                    *cursor_stack = Some(ItemStack::new(slot_stack.item, take));
                    self.input_slots[index] = if remain > 0 {
                        Some(ItemStack::new(slot_stack.item, remain))
                    } else {
                        None
                    };
                } else {
                    *cursor_stack = Some(slot_stack);
                    self.input_slots[index] = None;
                }
            }
            (Some(cur), None) => {
                if right_click {
                    self.input_slots[index] = Some(ItemStack::new(cur.item, 1));
                    *cursor_stack = if cur.count > 1 {
                        Some(ItemStack::new(cur.item, cur.count - 1))
                    } else {
                        None
                    };
                } else {
                    self.input_slots[index] = Some(cur);
                    *cursor_stack = None;
                }
            }
            (Some(cur), Some(slot_stack)) => {
                if cur.item == slot_stack.item {
                    if right_click {
                        if slot_stack.count < MAX_STACK {
                            self.input_slots[index] =
                                Some(ItemStack::new(slot_stack.item, slot_stack.count + 1));
                            *cursor_stack = if cur.count > 1 {
                                Some(ItemStack::new(cur.item, cur.count - 1))
                            } else {
                                None
                            };
                        }
                    } else {
                        let space = MAX_STACK - slot_stack.count;
                        let transfer = cur.count.min(space);
                        self.input_slots[index] =
                            Some(ItemStack::new(slot_stack.item, slot_stack.count + transfer));
                        let left = cur.count - transfer;
                        *cursor_stack = if left > 0 {
                            Some(ItemStack::new(cur.item, left))
                        } else {
                            None
                        };
                    }
                } else {
                    self.input_slots[index] = Some(cur);
                    *cursor_stack = Some(slot_stack);
                }
            }
        }

        true
    }

    /// Drena todos os itens residuais da grade (ao fechar a estação/inventário)
    /// para serem devolvidos ao inventário do jogador ou dropados no chão.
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
