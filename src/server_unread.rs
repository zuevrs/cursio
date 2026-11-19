//! What a pane holds for its program to read (b2684).
//!
//! What a window types and what the terminal answers to the program's questions (where the cursor is, what the terminal is, what colour the background has, how big the window is) are
//! handed to a queue that the pane's writer thread takes from and writes into the terminal. A program that asks and does not read holds that thread up in `write_all`, and until now the
//! queue behind it had no end: a program that printed `ESC [ 6 n` over and over filled the server's memory with answers that nobody would read. The pane counts what is in the queue
//! and in the thread's hand, and the terminal's answers (not what a person typed, which is never thrown away) are not made while it holds `MOST_UNREAD`; each one that is not made is
//! counted, and the pane's notices say once that it happened. When the program reads again the answers go on.

use super::*;
use std::sync::atomic::AtomicUsize;

/// The most that a pane holds that its program has not read, typed text and answers together. An answer is a few bytes, so this is thousands of answers: more than any program
/// that reads at all lets wait.
pub(super) const MOST_UNREAD: usize = 64 * 1024;

/// What a pane has handed to its writer and the writer has not yet written, and what was thrown away.
#[derive(Default)]
pub(super) struct Unread {
    /// The bytes in the writer's queue and in its hand. The writer takes from it (`written`), so it is shared with the thread.
    pub(super) bytes: Arc<AtomicUsize>,
    /// How many answers were not made because the pane held `MOST_UNREAD`.
    pub(super) dropped: AtomicUsize,
    /// Whether the pane's notices have said that answers were dropped.
    pub(super) told: AtomicBool,
}

/// `size` bytes that were handed to the writer of a pane are written (or it cannot write any more): they are no longer held.
pub(super) fn written(unread: &AtomicUsize, size: usize) {
    let _ = unread.try_update(Ordering::Relaxed, Ordering::Relaxed, |held| Some(held.saturating_sub(size)));
}

/// What the pane's notices say, once, when answers were dropped (`Server::banner`: the banner that `cursio notify` shows).
const TITLE: &str = "Answers dropped";
const WORDS: &str = "A program here keeps asking the terminal questions and does not read the answers, so the answers are dropped.";

impl Pane {
    /// What the terminal answers to a question of the program: written as what a person typed is, unless the pane already holds `MOST_UNREAD`, and then it is thrown away and counted.
    /// What a person typed is never thrown away (`Pane::write` queues it whatever is held).
    pub(super) fn reply(&self, bytes: Vec<u8>) {
        if bytes.is_empty() {
            return;
        }
        if self.unread.bytes.load(Ordering::Relaxed) >= MOST_UNREAD {
            self.unread.dropped.fetch_add(1, Ordering::Relaxed);
            return;
        }
        self.write(bytes);
    }
}

impl Server {
    /// Says in the pane's notices, once, that its answers were dropped. Called with the pane's lock let go: a notice goes to the windows. It is said when a window has been told, so a pane
    /// that no window looked at when it began to drop is told of when one does, and it is not said again to the windows that were told.
    pub(super) fn tell_dropped_answers(&self, pane: &Pane) {
        if pane.unread.dropped.load(Ordering::Relaxed) == 0 || pane.unread.told.load(Ordering::Relaxed) {
            return;
        }
        if let Reply::Banner { windows, .. } = self.banner(WORDS, Some(TITLE), Some(pane.id))
            && windows > 0
        {
            pane.unread.told.store(true, Ordering::Relaxed);
        }
    }
}
