//! The messages that waited in a session that the agent would not open again (`session.rs`).
//!
//! A Thread that goes back to a session can be given a new one in its place: the agent can neither load nor resume it, a return of which the window holds every row is turned down, a session
//! that nobody spoke in was never filed. What the person wrote and did not send (the messages that wait behind a turn, kept by the folder and the session: `save_queue`) is kept for the session
//! that was asked for, and the new one has another name: read by that name the list was not found, and the first list that the new session wrote took its place. The messages come back as they
//! do for a session that is opened again (`restore_queue`): shown waiting in the Thread, and sent by no one but the person.
//!
//! Only the list of the exact session that the Thread asked for, in its own folder, is read, and once. It is kept under the name of the new session from then on, and under the old name as well
//! while anything waits, for a window that was not saved since the change still names the old one: a Thread that goes back by that name finds them again. When nothing waits any more both are
//! cleared together, so that what was sent or taken back is not given twice.
//!
//! A return to an agent that was in the Thread, of which the window holds every row (`--held`), is given nothing, whether the agent opens the session or turns it down (`restore_queue`): what
//! waited when the Thread was let go of was put back in the field of the Thread that took its place, and the list that the old agent kept for the session stays as it was. Given again it would
//! be said twice, and the first words that the window then says to the new session, which tell it what was said before, would let the messages go before the person pressed anything.

use super::*;
use std::cell::Cell;

/// What became of the list that was kept for the session that was refused.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
enum List {
    /// Not read yet: it is read once, when the new session is up.
    #[default]
    Unread,
    /// It came back into the Thread, and is kept under both names until nothing waits.
    Kept,
    /// There was none, or nothing waits any more: nothing is kept under the old name.
    Done,
}

/// The session that a Thread went back to and its agent would not open, and what became of the list of the messages that waited in it (a `Cell`, for `save_queue` only borrows the Thread).
#[derive(Debug, Default)]
pub(super) struct Refused {
    session: Option<String>,
    list: Cell<List>,
}

impl Engine {
    /// The agent would not open the session `asked`, and a new one is begun in its place. `held`: the window holds every row of it, and what waited in it is in the field already.
    pub(super) fn queue_gives_up(&mut self, asked: Option<String>, held: bool) {
        self.refused = Refused { session: asked.filter(|session| !held && !session.is_empty()), list: Cell::new(List::Unread) };
    }

    /// The name of the list of the refused session where it is still to be read: once, when the session that took its place is up.
    pub(super) fn refused_unread_key(&self) -> Option<String> {
        self.refused_unread_session().map(|session| self.queue_key(session))
    }

    pub(super) fn refused_unread_session(&self) -> Option<&str> {
        self.refused.session.as_deref().filter(|_| self.refused.list.get() == List::Unread)
    }

    /// The name of the list of the refused session while it is kept beside the Thread's own: from the time its messages came back until nothing waits.
    pub(super) fn refused_kept_key(&self) -> Option<String> {
        let session = self.refused.session.as_deref().filter(|_| self.refused.list.get() == List::Kept)?;
        Some(self.queue_key(session))
    }

    /// The list of the refused session was read: it is kept while the messages that came back wait, and not at all where there were none.
    pub(super) fn refused_read(&self, found: bool) {
        self.refused.list.set(if found { List::Kept } else { List::Done });
    }

    /// The list of the Thread was written: where nothing waits, the one of the refused session went with it (both are written together) and is not kept again.
    pub(super) fn refused_written(&self, emptied: bool) {
        if emptied && self.refused.list.get() == List::Kept {
            self.refused.list.set(List::Done);
        }
    }
}
