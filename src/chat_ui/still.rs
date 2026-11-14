//! A Thread that is kept as its last picture (build226, `workspace::switch_picture`).
//!
//! When a pane is switched from its Thread to the agent's own screen, the Thread's last frame stays in the pane for the second or two that the screen takes to draw, and
//! the head says that the screen is on its way. The view of the Thread is what is kept, and it is made still: no timer of its own counts in it (the seconds of a turn at
//! work), no frame is asked for by what moves in it, the find strip that was open is not drawn, and the pane it was in no longer tells it anything (the pane is gone, and
//! its program is ended by the switch, which the Thread must not draw as a Thread that ended). The pointer does not reach it, which a guard over it sees to; the wheel does.

use super::*;

impl ChatView {
    /// Whether the view has drawn a whole frame, and is a Thread and not the card of a Thread that could not be drawn: the only kind of view that is worth keeping as a picture.
    pub(crate) fn has_drawn(&self) -> bool {
        self.drawn && self.undrawn.is_none()
    }

    /// The view is kept only to be looked at from now on, as the last frame it had.
    pub(crate) fn keep_still(&mut self, cx: &mut Context<Self>) {
        self.still = true;
        self.terminal.read(cx).stop_listening();
        cx.notify();
    }

    /// Whether the view is kept as a picture (`keep_still`).
    #[cfg(test)]
    pub(crate) fn is_still(&self) -> bool {
        self.still
    }

    /// The view as it is before its first frame, for the test of a Thread that has no picture to keep.
    #[cfg(test)]
    pub(crate) fn forget_drawing(&mut self) {
        self.drawn = false;
    }

    /// Whether the reader has been taken up from the end of the list, for the test that the wheel still scrolls the Thread that is kept still while a switch is on its way.
    #[cfg(test)]
    pub(crate) fn scrolled_away(&self, cx: &gpui_kit::App) -> bool {
        self.list.read(cx).is_scrolled_up()
    }
}
