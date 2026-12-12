//! The words that an agent started by hand was typed with, for the layout to keep (`SavedAgent::command`), and the session that it names in them (`SavedAgent::session`).
//!
//! A start line that the window typed is kept by its pane (`Terminal::initial_command`); an agent that a person started in a shell has none, and came back after a restart as the
//! card's plain line, without the model, the level of thought or the word of power it was typed with, and with no session where the agent reports none. Its own words are read
//! from the process table (`loop_words_of`), and only what its card names is kept (`vendors::restore_flags`: a key typed inline, a prompt or a file never is), with the one id that
//! the flag of the card that goes back to a session is given (`vendors::restart_session`). The layout is saved at almost every touch of the window, so the table is read once
//! for each program that comes in front of a pane and not at every save.

use super::*;
use crate::sessions::Product;
use crate::terminal::Terminal;
use std::time::UNIX_EPOCH;

/// How many times the words of a program that could not be found are asked for again before they are let go: a program that has just come in front may not be in the table yet.
const TRIES: u8 = 3;

/// What was read for a pane, and the program that it was read for.
pub(super) struct Read {
    /// The program in front (its name and the second it began): another program is read again, the same one is not.
    program: (Option<String>, Option<u64>),
    line: Option<String>,
    /// The session that the words name for themselves, none where they name none or leave a doubt.
    session: Option<String>,
    /// How many times in a row the words of this program were not found.
    unread: u8,
}

impl Workspace {
    /// The start line to keep for the agent `product` that a person started by hand in pane `id` (`vendors::restore_flags::typed_line`), none where it was typed with nothing that its
    /// card names, where its words cannot be read (a computer that is not this one, Windows) or where they name another agent.
    pub(super) fn line_typed_by_hand(&self, id: PaneId, product: Product, terminal: &Terminal) -> Option<String> {
        self.read_by_hand(id, product, terminal).0
    }

    /// The session that the agent `product` in pane `id` was started with in its own words (`opencode --session ID`), for an agent that reports none: told by the line and never found by
    /// a guess (`vendors::restart_session`). None where the words name none, name more than one, or cannot be read (the same cases as `line_typed_by_hand`).
    pub(super) fn session_typed_by_hand(&self, id: PaneId, product: Product, terminal: &Terminal) -> Option<String> {
        self.read_by_hand(id, product, terminal).1
    }

    /// The line and the session of the agent in pane `id`, read together from one look at its words and kept for as long as the same program is in front.
    fn read_by_hand(&self, id: PaneId, product: Product, terminal: &Terminal) -> (Option<String>, Option<String>) {
        let began = terminal.program_began().duration_since(UNIX_EPOCH).ok().map(|after| after.as_secs());
        let program = (terminal.process.clone(), began);
        let mut kept = self.typed_by_hand.borrow_mut();
        // A pane that is gone takes what was read for it away.
        kept.retain(|pane, _| self.panes.contains_key(pane));
        let before = kept.get(&id).filter(|read| read.program == program);
        if let Some(read) = before.filter(|read| read.unread == 0 || read.unread >= TRIES) {
            return (read.line.clone(), read.session.clone());
        }
        let unread = before.map_or(0, |read| read.unread);
        let words = self.loop_words_of(id);
        let card = product.spec().id;
        let line = words.as_deref().and_then(|words| crate::vendors::restore_flags::typed_line(card, words));
        let session = words.as_deref().and_then(|words| crate::vendors::restart_session::session_named_by(card, words));
        kept.insert(id, Read { program, line: line.clone(), session: session.clone(), unread: if words.is_some() { 0 } else { unread + 1 } });
        (line, session)
    }
}
