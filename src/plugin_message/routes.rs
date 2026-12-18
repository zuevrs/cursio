//! Which window's half is asked for the tree of a message, and what becomes of an ask when the window that it went to is gone.
//!
//! The book of messages is one for the whole app, since the rows of a Thread are drawn by functions that know no window; but the code of a plugin runs in a half that each window has of its own, and
//! an answer comes back to the window whose half made it. So an ask is given to ONE half, the book is told which, and only that window can answer it. The window that came last is asked first, and a
//! window whose half is not there (it has not started, or it has stopped) is passed over for the one before it. When a window is closed, what was given to it is never answered: the book takes those
//! asks back with no fault to the plugin, the messages are asked for again the next time they are drawn, and a window that is left is the one asked. With no window left nobody draws.
//!
//! This file has no window and no clock either: a route is whatever the caller makes of "give this ask to a half" (`take`), so that two windows, and a window that closes, can be played without any.

use std::time::Instant;

use super::book::{Ask, Book, Moved};

/// The windows that can be asked, in the order they came.
pub struct Routes<R> {
    list: Vec<(u64, R)>,
}

impl<R> Default for Routes<R> {
    fn default() -> Self {
        Routes { list: Vec::new() }
    }
}

impl<R> Routes<R> {
    /// A window can be asked from now on, and is asked before the others. A window that was there already is put as the last that came, as it is now.
    pub fn install(&mut self, window: u64, route: R) {
        self.list.retain(|(known, _)| *known != window);
        self.list.push((window, route));
    }

    /// Whether there is no window to ask.
    pub fn is_empty(&self) -> bool {
        self.list.is_empty()
    }

    /// The windows in the order that they are asked: what a test reads.
    #[cfg(test)]
    pub fn asked_in_order(&self) -> Vec<u64> {
        self.list.iter().rev().map(|(window, _)| *window).collect()
    }
}

/// Gives each ask to the newest window whose half takes it (`take` says whether it did) and tells the book which window has it, so that only that window's answer is taken. An ask that no window takes
/// is given up: it would never be answered, and the place that it holds would keep every other message from being asked. What waited for room behind it goes out in its place.
pub fn send<W: Clone + PartialEq, R>(book: &mut Book<W>, routes: &Routes<R>, asks: Vec<Ask>, now: Instant, take: impl Fn(&R, &Ask) -> bool) {
    let mut asks = asks;
    while !asks.is_empty() {
        let mut lost = Vec::new();
        for ask in &asks {
            match routes.list.iter().rev().find(|entry| take(&entry.1, ask)) {
                Some((window, _)) => book.routed(ask.id, *window),
                None => lost.push(ask.id),
            }
        }
        asks = if lost.is_empty() { Vec::new() } else { book.give_up(&lost, now).asks };
    }
}

/// A window is gone (it was closed): it is not asked again, and what was given to it is taken back (`Book::withdraw_from`). What comes back is the windows that drew those messages, which draw them
/// again, and the asks that can go now, which are for `send`. When it was the last window nobody can answer, so no plugin draws until a window that comes says so again.
pub fn leave<W: Clone + PartialEq, R>(book: &mut Book<W>, routes: &mut Routes<R>, window: u64, now: Instant) -> Moved<W> {
    routes.list.retain(|(known, _)| *known != window);
    let mut moved = book.withdraw_from(window, now);
    if routes.is_empty() {
        book.set_provider(None);
        moved.asks.clear();
    }
    moved
}
