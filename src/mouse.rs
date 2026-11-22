//! Mouse reports for programs that ask for them (vim, htop, lazygit, tmux).

use alacritty_terminal::term::TermMode;
use gpui_kit::Modifiers;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Button {
    Left,
    Middle,
    Right,
}

impl Button {
    fn code(self) -> u8 {
        match self {
            Button::Left => 0,
            Button::Middle => 1,
            Button::Right => 2,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Action {
    Press(Button),
    Release(Button),
    /// The pointer moved; `Some` while a button is held.
    Motion(Option<Button>),
    WheelUp,
    WheelDown,
}

/// Whether the program wants to hear about this action at all.
pub fn wanted(action: Action, mode: TermMode) -> bool {
    match action {
        Action::Press(_) | Action::Release(_) | Action::WheelUp | Action::WheelDown => {
            mode.intersects(TermMode::MOUSE_MODE)
        }
        Action::Motion(Some(_)) => mode.intersects(TermMode::MOUSE_DRAG | TermMode::MOUSE_MOTION),
        Action::Motion(None) => mode.contains(TermMode::MOUSE_MOTION),
    }
}

/// The escape sequence for an action at a zero-based cell.
pub fn encode(
    action: Action,
    col: usize,
    row: usize,
    modifiers: &Modifiers,
    mode: TermMode,
) -> Option<Vec<u8>> {
    if !wanted(action, mode) {
        return None;
    }
    let sgr = mode.contains(TermMode::SGR_MOUSE);

    let mut code = match action {
        Action::Press(button) => button.code(),
        // The old protocol cannot say which button was released.
        Action::Release(button) => {
            if sgr {
                button.code()
            } else {
                3
            }
        }
        Action::Motion(Some(button)) => button.code() + 32,
        Action::Motion(None) => 3 + 32,
        Action::WheelUp => 64,
        Action::WheelDown => 65,
    };
    if modifiers.shift {
        code += 4;
    }
    if modifiers.alt {
        code += 8;
    }
    if modifiers.control {
        code += 16;
    }

    let (x, y) = (col + 1, row + 1);
    if sgr {
        let last = if matches!(action, Action::Release(_)) {
            'm'
        } else {
            'M'
        };
        return Some(format!("\x1b[<{code};{x};{y}{last}").into_bytes());
    }

    // The old encoding is one byte per number, offset by 32: the last that a byte can name is the 223rd (32 + 223 is 255).
    if x > 223 || y > 223 {
        return None;
    }
    Some(vec![
        0x1b,
        b'[',
        b'M',
        32 + code,
        32 + x as u8,
        32 + y as u8,
    ])
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sgr_press_and_release() {
        let mode = TermMode::MOUSE_REPORT_CLICK | TermMode::SGR_MOUSE;
        let none = Modifiers::none();
        assert_eq!(
            encode(Action::Press(Button::Left), 4, 9, &none, mode).unwrap(),
            b"\x1b[<0;5;10M"
        );
        assert_eq!(
            encode(Action::Release(Button::Left), 4, 9, &none, mode).unwrap(),
            b"\x1b[<0;5;10m"
        );
    }

    #[test]
    fn nothing_is_sent_when_the_program_did_not_ask() {
        let none = Modifiers::none();
        assert!(encode(Action::Press(Button::Left), 0, 0, &none, TermMode::NONE).is_none());
        // Plain click reporting does not include motion.
        assert!(
            encode(
                Action::Motion(Some(Button::Left)),
                0,
                0,
                &none,
                TermMode::MOUSE_REPORT_CLICK
            )
            .is_none()
        );
    }

    #[test]
    fn old_protocol_is_offset_by_32() {
        let mode = TermMode::MOUSE_REPORT_CLICK;
        let none = Modifiers::none();
        assert_eq!(
            encode(Action::WheelUp, 0, 0, &none, mode).unwrap(),
            vec![0x1b, b'[', b'M', 32 + 64, 33, 33]
        );
    }
}

#[cfg(test)]
mod old_edge_tests;
