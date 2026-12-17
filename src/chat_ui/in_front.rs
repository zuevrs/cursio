//! Whether the Thread is in front: the tab that holds it is the one the window shows.
//!
//! A Thread in a tab behind the one in front is not drawn, but its own clocks went on: the beat of a second that counts the seconds of a turn (`time_keeping`) woke it each
//! second, and the pace of an answer (`reveal`) set a timer and made the rows again at each step, for a screen that nobody had. The window knows which tabs it shows (it
//! tells the history of each pane the same, `Workspace::tune_history`), so it tells each Thread, and a Thread that is behind keeps no beat and paces no answer: what comes is in view
//! whole, as it is for a window that is covered (`window_seen`). What the Thread knows is the same as before: its log, the rows, the questions that wait and the marks that say
//! it rang are all kept as they come, and the window's tabs and rail read them from the log of the program and not from this view.
//!
//! A Thread that was never told is in front: a view that no window holds (a test's, a Thread of its own window) is a view like any other.

use super::*;

impl ChatView {
    /// The window tells that the Thread is in a tab behind the one in front, or that it is in front again. Going behind lets go of the pace of an answer at once; coming to the front
    /// begins the beat again where something is counted, and draws the Thread, so that the seconds that it shows are of this moment and not of the last time it was seen.
    ///
    /// The window says this from inside its own update (a click on a tab, a key, a tab that closes), where it is leased and cannot be read. What the beat counts includes what only the window
    /// knows (`counts_a_making` asks it for the room of the field of a Thread that has not begun), so the beat is looked at when that update is over and not here.
    pub(crate) fn set_in_front(&mut self, in_front: bool, cx: &mut Context<Self>) {
        if !in_front {
            // A reading aloud that went on over a Thread that nobody sees would have nothing to stop it by (`read_aloud_hold`).
            self.read_aloud_hold(cx);
        }
        if !self.reveal.set_behind(!in_front) {
            return;
        }
        if in_front {
            let view = cx.weak_entity();
            cx.defer(move |cx| {
                view.update(cx, |view, cx| view.keep_time(cx)).ok();
            });
            cx.notify();
        } else {
            self.reveal_frame(cx);
        }
    }

    /// Whether the window has told that the Thread is in a tab behind the one in front: for the tests.
    #[cfg(test)]
    pub(crate) fn is_in_front(&self) -> bool {
        !self.reveal.is_behind()
    }

    /// Whether the beat of a second is running: for the tests.
    #[cfg(test)]
    pub(crate) fn keeps_the_beat(&self) -> bool {
        self.clock
    }

    /// Whether a timer is set for the next step of the pace of an answer: for the tests.
    #[cfg(test)]
    pub(crate) fn has_pace_timer(&self) -> bool {
        self.reveal.is_asleep()
    }
}
