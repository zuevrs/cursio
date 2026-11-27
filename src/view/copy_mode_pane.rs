//! The pane's side of copy mode (`crate::copy_mode`): what the view does when the mode begins, when a key comes and when it ends, and the badge it draws while the
//! mode is on.
//!
//! The mode itself is the library's vi mode on the pane's screen (the cursor, the selection and the scrolling are its) with the keys of `copy_mode::TABLE` over it. The view
//! keeps `copy_mode` for what is not the screen's (a count that is being typed, the last search) and checks in each frame that the screen is still in the mode, so that a
//! reset that the program sends does not leave the pane taking keys for a mode that is gone.

use super::*;
use crate::copy_mode::{self, PaletteLine, Press, State, Step};

/// What is done to the screen of a pane that is in copy mode: a key that was pressed, or a line of the palette.
enum Did<'a> {
    Key(&'a Press),
    Line(PaletteLine),
}

impl TerminalView {
    /// Whether the pane is in copy mode.
    #[cfg(test)]
    pub fn in_copy_mode(&self) -> bool {
        self.copy_mode.is_some()
    }

    /// The key of copy mode, or the palette's line: the pane goes into the mode, or out of it.
    pub(super) fn enter_copy_mode(&mut self, _: &EnterCopyMode, _window: &mut Window, cx: &mut Context<Self>) {
        self.toggle_copy_mode(cx);
    }

    /// Takes the pane into copy mode, or out of it when it is in. False when the screen could not be taken into the mode.
    pub fn toggle_copy_mode(&mut self, cx: &mut Context<Self>) -> bool {
        if self.copy_mode.is_some() {
            self.leave_copy_mode(false, cx);
            return true;
        }
        self.settle_smooth(cx);
        // Text that was being composed and the list that Tab offered belong to the keyboard that the mode takes over.
        self.marked_text = None;
        self.offer = None;
        let state = {
            let terminal = self.terminal.read(cx);
            let mut term = terminal.term.lock();
            // A screen that was left in the library's vi mode (the view of the pane was made again over it) is put out of it first, so that the mode begins on one that is not.
            if term.mode().contains(TermMode::VI) {
                term.toggle_vi_mode();
            }
            State::begin(&mut term)
        };
        self.copy_mode = state;
        cx.notify();
        self.copy_mode.is_some()
    }

    /// Ends copy mode when the pane is in it. With `keep` the view and the selection stay where they are (a copy, a press of the pointer, a paste: what was copied is in sight,
    /// and what the pointer selects next is its own); without it the pane goes back to where it was scrolled to when the mode began and the selection goes.
    pub fn leave_copy_mode(&mut self, keep: bool, cx: &mut Context<Self>) {
        let Some(state) = self.copy_mode.take() else { return };
        {
            let terminal = self.terminal.read(cx);
            let mut term = terminal.term.lock();
            state.finish(&mut term, keep);
        }
        cx.notify();
    }

    /// Drops copy mode when the screen is no longer in the library's vi mode: a program reset it, or the screen was taken from under the pane.
    pub(super) fn copy_mode_still_on(&mut self, cx: &mut Context<Self>) {
        if self.copy_mode.is_none() {
            return;
        }
        let on = self.terminal.read(cx).term.lock().mode().contains(TermMode::VI);
        if !on {
            self.copy_mode = None;
        }
    }

    /// A key while the pane is in copy mode: the table of the mode answers it, and the mode ends when the table says so. A copy that comes to nothing (the cells were blanks)
    /// leaves the mode on and says so in the badge.
    pub(super) fn copy_mode_key(&mut self, keystroke: &gpui_kit::Keystroke, cx: &mut Context<Self>) {
        let press = Press::of(keystroke);
        self.copy_mode_did(Did::Key(&press), cx);
    }

    /// A line of the palette for the mode (`copy_mode::PaletteLine`, b4267): it is done as the key that it stands for is, by the same function of the mode, and ends the mode when that says so. A pane that is
    /// not in the mode is taken into it first, except by `Exit`, which has nothing to end. False when the screen could not be taken into the mode.
    pub fn copy_mode_line(&mut self, line: PaletteLine, cx: &mut Context<Self>) -> bool {
        if self.copy_mode.is_none() {
            if line == PaletteLine::Exit {
                return true;
            }
            if !self.toggle_copy_mode(cx) {
                return false;
            }
        }
        if line != PaletteLine::Enter {
            self.copy_mode_did(Did::Line(line), cx);
        }
        true
    }

    /// Does `did` to the screen of the pane in the mode, and goes on with what the mode says is next.
    fn copy_mode_did(&mut self, did: Did<'_>, cx: &mut Context<Self>) {
        let Some(mut state) = self.copy_mode.take() else { return };
        let step = {
            let terminal = self.terminal.read(cx);
            let mut term = terminal.term.lock();
            term.mode().contains(TermMode::VI).then(|| match did {
                Did::Key(press) => state.press(&mut term, press),
                Did::Line(line) => state.line(&mut term, line),
            })
        };
        match step {
            // The screen left the mode by itself: the mode is over with it.
            None => {}
            Some(Step::Stay) => self.copy_mode = Some(state),
            Some(Step::Leave { copy: false }) => {
                self.copy_mode = Some(state);
                self.leave_copy_mode(false, cx);
            }
            Some(Step::Leave { copy: true }) => {
                self.copy_mode = Some(state);
                if self.copy_selection(cx) {
                    self.leave_copy_mode(true, cx);
                } else if let Some(state) = self.copy_mode.as_mut() {
                    state.nothing_copied();
                }
            }
        }
        cx.notify();
    }

    /// The badge that says that the pane is in copy mode, or nothing when it is not.
    pub(super) fn copy_mode_badge(&self, cx: &mut Context<Self>) -> Option<gpui_kit::AnyElement> {
        let Some(state) = self.copy_mode.as_ref() else {
            crate::probe::forget_exact(copy_mode::badge::NAME);
            return None;
        };
        let status = {
            let terminal = self.terminal.read(cx);
            let term = terminal.term.lock();
            state.status(&term)
        };
        Some(copy_mode::badge::badge(&self.theme, &status))
    }
}
