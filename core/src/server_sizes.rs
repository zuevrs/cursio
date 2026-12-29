//! Two windows of two sizes on one pane (build108, t4; the hunt line b492). A pane has ONE size: its terminal, and the program in it, are told
//! one. When two windows look at it at the size of their own space, the one that asked last has a pane that fits, and what the other draws is
//! cut at a width that the program does not use: its lines wrap in the wrong place and nothing says why. Before this rule nobody told that
//! window. It was not even left alone: a window says its size again when it is shown a pane that is not at it (`Terminal::set_size`), so two
//! windows took the pane from each other for as long as either of them was shown a picture.
//!
//! The rule, in four lines:
//! - The pane's size is the one most recently asked for by a window. A window asks when its own space changes, and a click on its note asks again
//!   (an `Attach` that says a size: the one ask that is new when it is the same words again).
//! - The window that does not hold the pane is shown it at once as it is, by a picture (the debt of `Lag`, paid by the window's own writer
//!   thread), so that it knows what the pane's size is and does not draw it at its own.
//! - The same words again from a window that does not hold the pane are no ask: that is what a window of an older build says after it was
//!   shown a picture, and it must not take the pane back for it.
//! - When the window that holds the pane goes away, the pane goes to the window that asked before it, and the others are told.
//!
//! A pane that runs a Thread keeps the old rule (the last word is the pane's, nobody is told): its output carries the Thread's own events and
//! the grid it has is not what is shown (`Pane::broadcast_output`).

use super::*;

/// How many windows' last asks a pane keeps: the windows that look at a pane are a handful, and a pane that thousands of windows have passed
/// through must not grow a list. The oldest is let go of.
const MOST_ASKS: usize = 32;

/// What the windows asked of a pane's size, and whose ask is the pane's size now.
#[derive(Default)]
pub(super) struct Asks {
    /// The window whose ask the pane has, none while nobody has asked: a pane nobody asked about keeps the size it was started at.
    owner: Option<u64>,
    /// What each window asked for last, the oldest first, as `resize` clamps it (so that the same ask in other words is the same ask).
    last: Vec<(u64, Size)>,
}

impl Asks {
    /// Notes what a window asks for and says whether the pane is to take it. `applies` is false for a pane where the rule does not hold (a
    /// Thread's), which takes every ask as it always did; `explicit` is an ask that is new when it is the same words again.
    pub(super) fn note(&mut self, window: u64, size: Size, explicit: bool, applies: bool) -> bool {
        let size = clamped(size);
        let again = self.last.iter().any(|(id, was)| *id == window && *was == size);
        // What is not taken leaves everything as it was: the same words again are not an ask, and they do not make the window the last that asked.
        if applies && again && !explicit && self.owner.is_some_and(|owner| owner != window) {
            return false;
        }
        self.last.retain(|(id, _)| *id != window);
        self.last.push((window, size));
        if self.last.len() > MOST_ASKS {
            self.last.remove(0);
        }
        self.owner = Some(window);
        true
    }

    /// Forgets what a window asked, because it no longer looks at the pane. When the pane was the window's, it goes to the window that asked
    /// last among those that still look (`looking`, their numbers), and what that window asked is returned. None when the pane was not the
    /// window's, or when no other window has asked.
    pub(super) fn leave(&mut self, window: u64, looking: &[u64]) -> Option<(u64, Size)> {
        self.last.retain(|(id, _)| *id != window);
        if self.owner != Some(window) {
            return None;
        }
        self.owner = None;
        let heir = self.last.iter().rev().find(|(id, _)| looking.contains(id)).copied()?;
        self.owner = Some(heir.0);
        Some(heir)
    }

    /// Whose ask the pane's size is, and how many windows' asks are kept: what the tests read.
    #[cfg(any(test, test_support))]
    pub(super) fn owner(&self) -> Option<u64> {
        self.owner
    }

    #[cfg(any(test, test_support))]
    pub(super) fn remembered(&self) -> usize {
        self.last.len()
    }
}

/// The most columns and rows that a pane is made, or asked, to have: more than any screen shows (an 8K display of the smallest letters is some 1,500 by 450). A grid is held
/// whole, a size of 65,535 by 65,535 would ask a hundred gigabytes of the one server that every pane is in, and a window that cannot tell the size of its own cell says no less.
/// The window holds a snapshot that it is shown to the same two numbers (`Sink::restore`), which it reads from here: they are written once.
pub const MOST_COLS: u16 = 2000;
pub const MOST_ROWS: u16 = 1000;

/// A size as `resize` takes it: never fewer than two columns and one row, and never more than `MOST_COLS` and `MOST_ROWS`.
pub(super) fn clamped(size: Size) -> Size {
    Size { cols: size.cols.clamp(2, MOST_COLS), rows: size.rows.clamp(1, MOST_ROWS), ..size }
}

impl Client {
    /// Owes the window the pane as it is now and wakes its writer thread to pay the debt (see `Lag`): the pane changed its size under it and it
    /// knows only by a picture. The output that is queued for it at the old size is let go of (`Lag::stale`), as that of a window that fell behind.
    pub(super) fn owe_picture(&self, pane: u32) {
        if !self.alive.load(Ordering::Acquire) {
            return;
        }
        self.lag.owe(pane);
        if !self.lag.nudged.swap(true, Ordering::AcqRel) && self.out.try_send(Arc::new(Vec::new())).is_err() {
            self.lag.nudged.store(false, Ordering::Release);
        }
    }
}

impl Server {
    /// A window asks for a size: its `Request::Resize`, or its `Request::Attach` that says one (`explicit`). The pane takes it, and the other
    /// windows that look are shown the pane at its new size when that is not the one they have; or the ask is not taken (see the top of the file).
    pub(super) fn ask_size(&self, pane: &Pane, inner: &mut PaneInner, window: u64, size: Size, explicit: bool) {
        let applies = pane.chat.is_none() || inner.chat_over;
        if !inner.asks.note(window, size, explicit, applies) {
            return;
        }
        let before = (inner.size.cols, inner.size.rows);
        resize(pane, inner, size);
        if applies && (inner.size.cols, inner.size.rows) != before {
            Self::owe_pictures(pane, inner, Some(window));
        }
    }

    /// A window stops looking at the pane (`Request::Detach`, or its connection ended): what it asked is forgotten and, when the pane was
    /// its, the pane goes to the window that asked before it, which is told with all the others.
    pub(super) fn leave_pane(&self, pane: &Pane, window: u64) {
        let mut guard = lock(&pane.inner);
        let inner = &mut *guard;
        inner.unsubscribe(window);
        let looking: Vec<u64> = inner.subscribers.iter().map(|other| other.id).collect();
        let Some((_, size)) = inner.asks.leave(window, &looking) else {
            return;
        };
        let applies = pane.chat.is_none() || inner.chat_over;
        let before = (inner.size.cols, inner.size.rows);
        resize(pane, inner, size);
        if applies && (inner.size.cols, inner.size.rows) != before {
            Self::owe_pictures(pane, inner, None);
        }
    }

    /// Owes every window that looks at the pane, but `except`, the pane as it is now.
    fn owe_pictures(pane: &Pane, inner: &PaneInner, except: Option<u64>) {
        for other in inner.subscribers.iter().filter(|other| Some(other.id) != except) {
            other.owe_picture(pane.id);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn size(cols: u16, rows: u16) -> Size {
        Size { cols, rows, cell_w: 8, cell_h: 16 }
    }

    #[test]
    fn the_first_ask_is_taken_and_so_is_every_ask_of_the_window_that_holds_the_pane() {
        let mut asks = Asks::default();
        assert!(asks.note(1, size(100, 30), false, true));
        assert_eq!(asks.owner(), Some(1));
        assert!(asks.note(1, size(100, 30), false, true), "the window that holds the pane says the same again: nothing changes, and that is taken");
        assert!(asks.note(1, size(120, 40), false, true));
        assert_eq!(asks.remembered(), 1, "one window, one ask kept");
    }

    #[test]
    fn a_different_ask_of_another_window_is_taken_and_the_same_words_again_of_the_one_it_took_from_are_not() {
        let mut asks = Asks::default();
        asks.note(1, size(100, 30), false, true);
        assert!(asks.note(2, size(80, 24), false, true), "the window that asks last holds the pane");
        assert_eq!(asks.owner(), Some(2));
        assert!(!asks.note(1, size(100, 30), false, true), "a window of an older build says its size again when it is shown a pane at another: that is no ask");
        assert_eq!(asks.owner(), Some(2), "and the pane stays where it was");
        assert!(asks.note(1, size(90, 28), false, true), "its own space changed: that is an ask");
        assert_eq!(asks.owner(), Some(1));
    }

    #[test]
    fn the_same_words_again_with_a_click_are_an_ask() {
        let mut asks = Asks::default();
        asks.note(1, size(100, 30), false, true);
        asks.note(2, size(80, 24), false, true);
        assert!(asks.note(1, size(100, 30), true, true), "the note's click says the size again and the pane is to have it");
        assert_eq!(asks.owner(), Some(1));
    }

    #[test]
    fn a_pane_where_the_rule_does_not_apply_takes_every_ask() {
        let mut asks = Asks::default();
        asks.note(1, size(100, 30), false, false);
        asks.note(2, size(80, 24), false, false);
        assert!(asks.note(1, size(100, 30), false, false), "a Thread's pane is the last word's, as it always was");
        assert_eq!(asks.owner(), Some(1));
    }

    #[test]
    fn an_ask_of_no_size_is_the_smallest_size_and_the_smallest_size_again_is_the_same_ask() {
        let mut asks = Asks::default();
        asks.note(1, size(0, 0), false, true);
        asks.note(2, size(80, 24), false, true);
        assert!(!asks.note(1, size(2, 1), false, true), "no columns and no rows are two columns and one row, as `resize` has them");
    }

    #[test]
    fn what_is_kept_of_the_windows_that_were_has_a_bound() {
        let mut asks = Asks::default();
        for window in 0..1000u64 {
            asks.note(window, size(80 + (window % 7) as u16, 24), false, true);
        }
        assert_eq!(asks.remembered(), MOST_ASKS);
        assert_eq!(asks.owner(), Some(999));
    }

    #[test]
    fn the_window_that_held_the_pane_leaving_hands_it_to_the_one_that_asked_before_it_and_still_looks() {
        let mut asks = Asks::default();
        asks.note(1, size(100, 30), false, true);
        asks.note(2, size(80, 24), false, true);
        asks.note(3, size(60, 20), false, true);
        // The window that held it leaves; the one that asked before it has gone already, so it is the first.
        assert_eq!(asks.leave(3, &[1]), Some((1, size(100, 30))), "window 2 does not look any more, so the pane goes to 1");
        assert_eq!(asks.owner(), Some(1));
        assert_eq!(asks.leave(2, &[1]), None, "a window that did not hold the pane leaves and nothing changes");
        assert_eq!(asks.owner(), Some(1));
        assert_eq!(asks.leave(1, &[]), None, "the last window leaves: nobody has the pane");
        assert_eq!(asks.owner(), None);
        assert_eq!(asks.remembered(), 0);
    }

    #[test]
    fn a_window_that_never_asked_leaving_changes_nothing() {
        let mut asks = Asks::default();
        asks.note(1, size(100, 30), false, true);
        assert_eq!(asks.leave(9, &[1]), None);
        assert_eq!(asks.owner(), Some(1));
        assert_eq!(asks.remembered(), 1);
    }
}
