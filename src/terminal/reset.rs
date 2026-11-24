//! A terminal made new (`Reset terminal`; Rex calls it `TerminalAccess.reset`).
//!
//! A program that was killed in the middle of a drawing, or a file that was printed to the screen by mistake, leaves the emulator in a state that nothing in the pane will put right: the mouse
//! reported as letters on the line, the alternate screen on with no program to leave it, a scrolling region of three rows. What a terminal does when it reads `ESC c` is what this does: the
//! screen and the lines above it, the cursor, the modes, the tab stops, the scrolling region and the title are made new, and the size is kept. It is the window's copy of the screen that is made
//! new: the shell is asked to draw its prompt again, and the program that was running in the pane stays what it was.

use super::*;
use alacritty_terminal::event::EventListener;
use alacritty_terminal::vte::ansi::Handler;

/// The emulator made new, as `ESC c` makes it. On its own, so that what a reset does can be tried without a pane.
pub(super) fn reset_term<T: EventListener>(term: &mut Term<T>) {
    term.reset_state();
}

impl Terminal {
    /// Makes the pane's terminal new (`Reset terminal`) and has the shell draw its prompt at the top.
    pub fn reset(&self) {
        reset_term(&mut self.term.lock());
        // What a cleared screen does besides: the offset that a lightened history saved is let go of, and a search is told that what it found is gone.
        self.clear_scrollback();
        // Ctrl-L, as Clear screen does.
        self.input(&b"\x0c"[..]);
    }
}
