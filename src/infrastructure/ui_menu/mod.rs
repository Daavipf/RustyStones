pub mod inventory_layout;
pub mod layouts;
pub mod seed_input;

pub use inventory_layout::{InventoryLayout, UiSlotTarget};
pub use layouts::{first_clicked_action, GameOverLayout, MainMenuLayout, PauseMenuLayout};
pub use seed_input::SeedInputFieldState;

/// Ações de interface emitidas pelos cliques de mouse nos layouts de menu.
/// Mantém o `GlRenderer` desacoplado de regras de transição ou de mundo.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MenuAction {
    StartWorld,
    RandomizeSeed,
    ResumeGame,
    RespawnPlayer,
    QuitToMenu,
    ExitApp,
}

/// Caixa delimitadora 2D em coordenadas de tela (origem no canto superior esquerdo, em pixels).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct UiRect {
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
}

impl UiRect {
    #[inline]
    pub const fn new(x: f32, y: f32, w: f32, h: f32) -> Self {
        Self { x, y, w, h }
    }

    /// Hit-test idêntico ao utilizado no `InventoryLayout` para evitar
    /// dessincronização entre renderização e cliques de mouse.
    #[inline]
    pub fn contains(&self, mx: f32, my: f32) -> bool {
        mx >= self.x && mx <= self.x + self.w && my >= self.y && my <= self.y + self.h
    }

    #[inline]
    pub fn center(&self) -> (f32, f32) {
        (self.x + self.w * 0.5, self.y + self.h * 0.5)
    }
}

/// Representa um botão interativo nos menus da interface.
#[derive(Debug, Clone, PartialEq)]
pub struct MenuButton {
    pub rect: UiRect,
    pub label: &'static str,
    pub action: MenuAction,
}

impl MenuButton {
    #[inline]
    pub const fn new(rect: UiRect, label: &'static str, action: MenuAction) -> Self {
        Self {
            rect,
            label,
            action,
        }
    }

    #[inline]
    pub fn contains(&self, mx: f32, my: f32) -> bool {
        self.rect.contains(mx, my)
    }
}
