//! The roster of agents, read from the panes once for each frame that the window builds.
//!
//! `Workspace::agents` goes through every pane and its Thread, and one frame asks for it from the bar, from the head of each pane and from every list that names an
//! agent. While `render` builds a frame (`Scope`) the first ask reads the panes and the rest are given a copy of what it read. An ask outside a frame (a key, a click, a
//! timer, the Board) reads the panes itself, so no handler is told a roster that is older than its own press.

use super::*;
use std::cell::RefCell;
use std::rc::Rc;

enum State {
    /// No frame is being built: every ask reads the panes.
    Idle,
    /// A frame is being built; nothing is kept until the first ask of the frame has read the panes.
    Open(Option<Vec<rail::Agent>>),
}

/// What the window keeps of the roster for the frame in hand. The cell is shared with the `Scope` that ends the frame, which is why `Scope` needs no borrow of the window.
#[derive(Clone)]
pub(super) struct Frame(Rc<RefCell<State>>);

impl Default for Frame {
    fn default() -> Self {
        Frame(Rc::new(RefCell::new(State::Idle)))
    }
}

/// A frame is being built until this is dropped.
pub(super) struct Scope(Rc<RefCell<State>>);

impl Frame {
    /// A frame begins: the first roster asked for from now until the scope ends is kept for the rest of them.
    pub(super) fn open(&self) -> Scope {
        *self.0.borrow_mut() = State::Open(None);
        Scope(self.0.clone())
    }

    /// The roster that the frame in hand has read, if it has read one.
    pub(super) fn kept(&self) -> Option<Vec<rail::Agent>> {
        match &*self.0.borrow() {
            State::Open(Some(roster)) => Some(roster.clone()),
            _ => None,
        }
    }

    /// The frame in hand keeps this roster for the asks that follow. Outside a frame nothing is kept.
    pub(super) fn keep(&self, roster: &[rail::Agent]) {
        if let State::Open(slot) = &mut *self.0.borrow_mut() {
            *slot = Some(roster.to_vec());
        }
    }

    /// Whether a frame is being built.
    #[cfg(test)]
    pub(super) fn is_open(&self) -> bool {
        matches!(&*self.0.borrow(), State::Open(_))
    }
}

impl Drop for Scope {
    fn drop(&mut self) {
        *self.0.borrow_mut() = State::Idle;
    }
}

/// What a test counts of the roster on its own thread: the asks made while a frame was being built, the reads of the panes, and those of the reads that a frame made.
#[cfg(test)]
#[derive(Clone, Copy, Default, Debug, PartialEq, Eq)]
pub(super) struct Count {
    pub(super) asked_in_frame: u32,
    pub(super) read: u32,
    pub(super) read_in_frame: u32,
}

#[cfg(test)]
std::thread_local! {
    static COUNT: std::cell::Cell<Count> = const { std::cell::Cell::new(Count { asked_in_frame: 0, read: 0, read_in_frame: 0 }) };
}

/// Someone asked for the roster (`in_frame`: while a frame was being built).
#[cfg(test)]
pub(super) fn count_ask(in_frame: bool) {
    COUNT.with(|count| {
        let was = count.get();
        count.set(Count { asked_in_frame: was.asked_in_frame + u32::from(in_frame), ..was });
    });
}

/// The panes are about to be read for a roster (`in_frame`: while a frame was being built).
#[cfg(test)]
pub(super) fn count_read(in_frame: bool) {
    COUNT.with(|count| {
        let was = count.get();
        count.set(Count { read: was.read + 1, read_in_frame: was.read_in_frame + u32::from(in_frame), ..was });
    });
}

/// What was counted on this thread so far.
#[cfg(test)]
pub(super) fn counted() -> Count {
    COUNT.with(std::cell::Cell::get)
}

#[cfg(all(test, feature = "offscreen"))]
#[path = "roster_frame_tests.rs"]
mod tests;
