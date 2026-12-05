use super::UiRect;

pub struct InventoryLayout {
    pub panel_x: f32,
    pub panel_y: f32,
    pub panel_w: f32,
    pub panel_h: f32,
    pub slot_size: f32,
    pub slot_rects: [(f32, f32, f32, f32); 36],
}

impl InventoryLayout {
    pub fn compute(width: f32, height: f32) -> Self {
        let cols = 9usize;
        let slot_size = 46.0;
        let gap = 6.0;
        let pad = 16.0;
        let section_gap = 16.0;

        let panel_w = cols as f32 * slot_size + (cols - 1) as f32 * gap + pad * 2.0;
        let panel_h = 34.0 + 4.0 * slot_size + 3.0 * gap + section_gap + pad;
        let panel_x = ((width - panel_w) * 0.5).floor();
        let panel_y = ((height - panel_h) * 0.5).floor();

        let mut slot_rects = [(0.0, 0.0, 0.0, 0.0); 36];

        // Slots 9..36: Grade interna 3x9
        let grid_start_y = panel_y + 34.0;
        for row in 0..3 {
            for col in 0..cols {
                let idx = 9 + row * cols + col;
                let sx = panel_x + pad + col as f32 * (slot_size + gap);
                let sy = grid_start_y + row as f32 * (slot_size + gap);
                slot_rects[idx] = (sx, sy, slot_size, slot_size);
            }
        }

        // Slots 0..9: Hotbar na base do painel do inventário
        let hotbar_y = grid_start_y + 3.0 * (slot_size + gap) + section_gap - gap;
        for col in 0..cols {
            let sx = panel_x + pad + col as f32 * (slot_size + gap);
            slot_rects[col] = (sx, hotbar_y, slot_size, slot_size);
        }

        Self {
            panel_x,
            panel_y,
            panel_w,
            panel_h,
            slot_size,
            slot_rects,
        }
    }

    pub fn slot_at(&self, mx: f32, my: f32) -> Option<usize> {
        self.slot_rects
            .iter()
            .position(|&(x, y, w, h)| mx >= x && mx <= x + w && my >= y && my <= y + h)
    }
}
