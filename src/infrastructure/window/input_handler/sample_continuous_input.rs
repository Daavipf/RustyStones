use glfw::{Action, CursorMode, Key, MouseButton};

use crate::domain::ports::InputState;

/// Lê o estado contínuo das teclas de movimento e dos botões do mouse segurados.
pub fn sample_continuous_input(
    window: &glfw::PWindow,
    inventory_open: bool,
    input: &mut InputState,
) {
    if inventory_open {
        return;
    }

    if window.get_key(Key::W) == Action::Press {
        input.forward += 1.0;
    }
    if window.get_key(Key::S) == Action::Press {
        input.forward -= 1.0;
    }
    if window.get_key(Key::D) == Action::Press {
        input.right += 1.0;
    }
    if window.get_key(Key::A) == Action::Press {
        input.right -= 1.0;
    }
    input.jump = window.get_key(Key::Space) == Action::Press;
    input.sneak = window.get_key(Key::LeftShift) == Action::Press;
    input.sprint = window.get_key(Key::LeftControl) == Action::Press;
    input.secondary_held = window.get_mouse_button(MouseButton::Button2) == Action::Press;
    // Só conta como "segurando" com o cursor capturado: o clique que recaptura o cursor
    // (após perder o foco) não deve iniciar a quebra de um bloco.
    input.primary_held = window.get_cursor_mode() == CursorMode::Disabled
        && window.get_mouse_button(MouseButton::Button1) == Action::Press;
}
