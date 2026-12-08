use super::UiRect;
use crate::application::game_state::ActiveUiOverlay;
use crate::domain::workstation::WorkstationKind;

/// Alvo unificado de hit-test para cliques e hover na tela de inventário / estação de trabalho.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum UiSlotTarget {
    Inventory(usize),
    CraftingInput(usize),
    CraftingOutput,
}

pub struct InventoryLayout {
    pub title: &'static str,
    pub panel_x: f32,
    pub panel_y: f32,
    pub panel_w: f32,
    pub panel_h: f32,
    pub slot_size: f32,
    pub slot_rects: [UiRect; 36],
    pub grid_dims: (usize, usize),
    pub crafting_input_count: usize,
    pub crafting_input_rects: [UiRect; 9],
    pub arrow_rect: UiRect,
    pub crafting_output_rect: UiRect,
}

impl InventoryLayout {
    pub fn compute(width: f32, height: f32, overlay: ActiveUiOverlay) -> Self {
        let cols = 9usize;
        let slot_size = 46.0;
        let gap = 6.0;
        let pad = 16.0;
        let header_h = 34.0;
        let section_gap = 16.0;

        let (title, (grid_w, grid_h)) = match overlay {
            ActiveUiOverlay::Workstation(kind) => {
                let spec = kind.spec();
                (spec.title, spec.input_dims)
            }
            ActiveUiOverlay::PlayerInventory | ActiveUiOverlay::None => ("INVENTARIO", (2, 2)),
        };

        let crafting_area_h = grid_h as f32 * slot_size + (grid_h.saturating_sub(1)) as f32 * gap;
        let panel_w = cols as f32 * slot_size + (cols - 1) as f32 * gap + pad * 2.0;
        let panel_h = header_h
            + crafting_area_h
            + section_gap
            + 4.0 * slot_size
            + 3.0 * gap
            + section_gap
            + pad;

        let panel_x = ((width - panel_w) * 0.5).floor();
        let panel_y = ((height - panel_h) * 0.5).floor();

        // Posicionamento da grade de entrada (2x2 no topo direito ou 3x3 centralizada no topo)
        let arrow_w = 34.0;
        let arrow_h = 22.0;
        let arrow_gap = 12.0;
        let output_size = slot_size + 4.0;
        let grid_px_w = grid_w as f32 * slot_size + (grid_w.saturating_sub(1)) as f32 * gap;
        let total_craft_w = grid_px_w + arrow_gap + arrow_w + arrow_gap + output_size;

        let craft_start_x = match overlay {
            ActiveUiOverlay::Workstation(WorkstationKind::CraftingTable3x3) => {
                (panel_x + (panel_w - total_craft_w) * 0.5).floor()
            }
            _ => (panel_x + panel_w - pad - total_craft_w).floor(),
        };
        let craft_start_y = panel_y + header_h;

        let mut crafting_input_rects = [UiRect::new(0.0, 0.0, 0.0, 0.0); 9];
        let crafting_input_count = (grid_w * grid_h).min(9);

        for row in 0..grid_h {
            for col in 0..grid_w {
                let idx = row * grid_w + col;
                if idx < 9 {
                    let sx = craft_start_x + col as f32 * (slot_size + gap);
                    let sy = craft_start_y + row as f32 * (slot_size + gap);
                    crafting_input_rects[idx] = UiRect::new(sx, sy, slot_size, slot_size);
                }
            }
        }

        let craft_center_y = craft_start_y + crafting_area_h * 0.5;
        let arrow_x = craft_start_x + grid_px_w + arrow_gap;
        let arrow_rect = UiRect::new(
            arrow_x,
            (craft_center_y - arrow_h * 0.5).floor(),
            arrow_w,
            arrow_h,
        );

        let out_x = arrow_x + arrow_w + arrow_gap;
        let crafting_output_rect = UiRect::new(
            out_x,
            (craft_center_y - output_size * 0.5).floor(),
            output_size,
            output_size,
        );

        // Slots 9..36: Grade interna 3x9
        let mut slot_rects = [UiRect::new(0.0, 0.0, 0.0, 0.0); 36];
        let grid_start_y = craft_start_y + crafting_area_h + section_gap;
        for row in 0..3 {
            for col in 0..cols {
                let idx = 9 + row * cols + col;
                let sx = panel_x + pad + col as f32 * (slot_size + gap);
                let sy = grid_start_y + row as f32 * (slot_size + gap);
                slot_rects[idx] = UiRect::new(sx, sy, slot_size, slot_size);
            }
        }

        // Slots 0..9: Hotbar na base do painel do inventário
        let hotbar_y = grid_start_y + 3.0 * (slot_size + gap) + section_gap - gap;
        for col in 0..cols {
            let sx = panel_x + pad + col as f32 * (slot_size + gap);
            slot_rects[col] = UiRect::new(sx, hotbar_y, slot_size, slot_size);
        }

        Self {
            title,
            panel_x,
            panel_y,
            panel_w,
            panel_h,
            slot_size,
            slot_rects,
            grid_dims: (grid_w, grid_h),
            crafting_input_count,
            crafting_input_rects,
            arrow_rect,
            crafting_output_rect,
        }
    }

    /// Hit-test unificado sobre slots de entrada do crafting, saída do crafting e inventário (0..36).
    pub fn hit_test(&self, mx: f32, my: f32) -> Option<UiSlotTarget> {
        for idx in 0..self.crafting_input_count {
            if self.crafting_input_rects[idx].contains(mx, my) {
                return Some(UiSlotTarget::CraftingInput(idx));
            }
        }

        if self.crafting_output_rect.contains(mx, my) {
            return Some(UiSlotTarget::CraftingOutput);
        }

        self.slot_rects
            .iter()
            .position(|rect| rect.contains(mx, my))
            .map(UiSlotTarget::Inventory)
    }
}
