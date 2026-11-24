//! An Option-click at a prompt moves the cursor of the line that is being typed to the cell that was clicked (`terminal.alt_click_moves_cursor`, b3631; Cursor and VS Code have it as
//! `altClickMovesCursor`). How many arrows that takes is `crate::alt_click`; this is the gesture: which press may be one, and what is done when the button is let go.
//!
//! The press begins a block selection as it always did (an Option-drag selects a block), so the move is made at the release, and only for a click: within half a second of the press and with
//! the pointer still over the cell that was pressed. The pane has to be at a prompt (a shell, with no screen of its own: `at_prompt`), on its live screen, and with no mouse reported to the
//! program. Shift, Control and Command held with Option are gestures of their own and make no move.

use super::*;
use crate::alt_click;
use std::time::{Duration, Instant};

/// How long a press and its release may be apart and still be a click: xterm.js, which VS Code and Cursor are made of, says half a second too.
const CLICK_WITHIN: Duration = Duration::from_millis(500);

/// A press of Option and the left button that may turn into a move when the button is let go: the cell it was over and the moment it came.
#[derive(Clone, Copy, Debug)]
pub(super) struct AltPress {
    cell: GridPoint,
    at: Instant,
}

/// Whether Option is the only key held (Alt on a PC): with Shift the click extends a selection, with Control or Command it is another gesture's, and with none it is the pane's own.
pub(super) fn alt_alone(modifiers: &gpui_kit::Modifiers) -> bool {
    modifiers.alt && !modifiers.shift && !modifiers.control && !modifiers.platform && !modifiers.function
}

/// Whether a press that was let go after `held` is still a click.
fn is_quick(held: Duration) -> bool {
    held <= CLICK_WITHIN
}

impl TerminalView {
    /// A press that may be an Option-click, kept for its release: none when the setting is off, when more than Option is held, when the pane is not at a prompt, is looking into its history, or has
    /// a program that takes the mouse (that click is the program's).
    pub(super) fn alt_click_begins(&self, event: &MouseDownEvent, cell: GridPoint, cx: &App) -> Option<AltPress> {
        if !self.alt_click_moves_cursor || event.click_count > 1 || !alt_alone(&event.modifiers) {
            return None;
        }
        let terminal = self.terminal.read(cx);
        let mode = terminal.mode();
        let live = terminal.term.lock().grid().display_offset() == 0;
        (live && !mode.intersects(TermMode::MOUSE_MODE) && self.at_prompt_with(mode, cx)).then_some(AltPress { cell, at: Instant::now() })
    }

    /// The left button is let go: if it is the click that was kept, the cursor of the line is taken to the cell, by the keys that would take it there.
    pub(super) fn alt_click_release(&mut self, press: AltPress, event: &MouseUpEvent, cx: &mut Context<Self>) {
        if !self.alt_click_moves_cursor || !is_quick(press.at.elapsed()) {
            return;
        }
        let (cell, _) = self.grid_point(event.position, cx);
        if cell != press.cell {
            return;
        }
        let terminal = self.terminal.read(cx);
        let mode = terminal.mode();
        let step = {
            let term = terminal.term.lock();
            // The screen is still as it was at the press: a program may have asked for the mouse, or the pane been scrolled, in between.
            if term.grid().display_offset() != 0 || mode.intersects(TermMode::MOUSE_MODE) {
                return;
            }
            // Where the typed part of the line begins, when that is known: the end of the prompt that the shell marked, or else the cell that the line was first followed from. A click on the
            // prompt goes there, and no further.
            let floor = crate::marks::marks(&term)
                .last()
                .filter(|mark| !mark.is_executed())
                .map(|mark| GridPoint::new(mark.line, alacritty_terminal::index::Column(usize::from(mark.column))))
                .or(match self.typing {
                    crate::suggest::Typing::From(start) => Some(start),
                    _ => None,
                });
            alt_click::steps_to(&term, cell, floor)
        };
        let Some(keys) = step.map(|step| step.keys(mode)).filter(|keys| !keys.is_empty()) else {
            return;
        };
        self.terminal.read(cx).write(keys);
        // What is known of the line stays as an arrow key at the prompt would leave it.
        if self.suggest || self.tab_menu {
            self.typing = self.typing.key(crate::suggest::Effect::Keeps, self.cursor(cx));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_option_alone_makes_the_click() {
        let held = |alt, shift, control, platform| gpui_kit::Modifiers { alt, shift, control, platform, function: false };
        assert!(alt_alone(&held(true, false, false, false)));
        assert!(!alt_alone(&held(false, false, false, false)), "a plain click is the pane's own");
        assert!(!alt_alone(&held(true, true, false, false)), "Shift extends a selection");
        assert!(!alt_alone(&held(true, false, true, false)));
        assert!(!alt_alone(&held(true, false, false, true)), "Command is the link's");
    }

    #[test]
    fn a_press_is_a_click_for_half_a_second() {
        assert!(is_quick(Duration::from_millis(120)));
        assert!(is_quick(CLICK_WITHIN));
        assert!(!is_quick(CLICK_WITHIN + Duration::from_millis(1)), "a press that is held is the start of a selection");
    }
}
