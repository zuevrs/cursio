//! The chip `Transcript` of the card of a helper of an agent that keeps what its helpers said in a file of its own, which is the one that Claude Code
//! has (`VendorSessionStore::helper_record`, the words are read by `claude_helper`): whether this agent is one of them, and the read of one helper's file when
//! the chip is pressed. omp has no such file here: its bridge asks omp for the helper's messages (`omp/read_helper`).
//!
//! The file is read by this program, where the agent runs, so a Thread of another computer reads the file that is on THAT computer, and the words go to the window as
//! the rows of the card, through the same `omp_helper::Words` that makes omp's, so that they are cut in the same way.

use super::*;
use std::io::{Error, ErrorKind};

impl Engine {
    /// The card's word for where the files of this agent's helpers are, for an agent that has them and is not run through omp's own protocol.
    fn helper_store(&self) -> Option<&'static dyn crate::vendors::VendorSessionStore> {
        if self.opts.omp_rpc {
            return None;
        }
        self.vendor().and_then(|card| card.sessions).filter(|store| store.keeps_helper_records())
    }

    /// Tells a window whether the card of a helper that is over can have the chip that reads its file (`Event::ReadsHelpers`), when that is not what it was last
    /// told. A window takes it as no until it hears, so an agent that keeps no such file is told nothing.
    pub(super) fn tell_reads_helpers(&mut self, out: &mut Vec<Out>) {
        let can = self.helper_store().is_some();
        let told = matches!(self.chat.reads_helpers, Some(chat::Event::ReadsHelpers { can: true }));
        if can != told {
            self.window(out, chat::Event::ReadsHelpers { can });
        }
    }

    /// The chip of a helper's card was pressed (`Input::ReadHelper`): the row that says that the file is being read, then what the file holds that the card does not,
    /// as rows of the card. A file that is not there is the last word on the helper and ends the read as one that found nothing; one that is there and cannot be read
    /// ends it as one that failed, which leaves the chip to ask again. `id` is the call that began the helper, which is what its file names, and `card` the call that holds
    /// the card.
    pub(super) fn read_helper_record(&mut self, id: &str, card: &str, out: &mut Vec<Out>) {
        let (id, card) = (id.trim(), card.trim());
        let Some(store) = self.helper_store().filter(|_| !id.is_empty() && !card.is_empty()) else { return };
        let Some(session) = self.session.clone() else { return };
        let (reading, began) = self.helper_words.reading(id, card);
        self.tell_helper_rows(&session, began, out);
        let found = match crate::sessions::homes_here() {
            Some(homes) => store.helper_record(store.home_in(&homes), &session, id).and_then(|file| crate::acp::claude_helper::words_in(&file)),
            None => Err(Error::new(ErrorKind::NotFound, "no folder of the agent was found here")),
        };
        let rows = match found {
            Ok(entries) => self.helper_words.read(&reading, &entries),
            Err(error) if error.kind() == ErrorKind::NotFound => self.helper_words.read_nothing(&reading, &crate::acp::claude_helper::not_found_words(&error)),
            Err(error) => self.helper_words.read_failed(&reading, &crate::acp::claude_helper::read_failed_words(&error)),
        };
        self.tell_helper_rows(&session, rows, out);
    }

    /// The rows of a helper's card, one update after another, as the agent's own updates are taken.
    pub(super) fn tell_helper_rows(&mut self, session: &str, updates: Vec<Value>, out: &mut Vec<Out>) {
        for update in updates {
            self.updated(&json!({"sessionId": session, "update": update}), out);
        }
    }

    /// A piece of the words of a Codex helper, which comes on the session of its own (`child` is that session, which is also the id of its card): the engine left such words out, and the card had
    /// the calls of the helper and none of what it said. They are held and told as rows of the card (`omp_helper::Words::child`), as omp's are, up to a bound; the count of what the bound left out is on
    /// the helper's row of the roster, for its panel to say. Only a helper that was announced has a card to hold them.
    pub(super) fn child_words(&mut self, child: &str, update: &Value, out: &mut Vec<Out>) {
        use crate::chat::{HELPER_TEXT, HELPER_THOUGHT};
        let kind = if text(update, "sessionUpdate") == Some("agent_thought_chunk") { HELPER_THOUGHT } else { HELPER_TEXT };
        let words = update.get("content").filter(|block| text(block, "type").is_none_or(|kind| kind == "text")).and_then(|block| text(block, "text")).unwrap_or_default();
        let Some(session) = self.session.clone() else { return };
        if words.is_empty() || !self.chat.roster.agents().iter().any(|agent| agent.id == child) {
            return;
        }
        let (mut rows, fresh) = self.helper_words.child(child, kind, text(update, "messageId"), words);
        // No turn is at work to end what the helper says, as it ends the words of one that is: they are told as they come, as the helper's calls are.
        if !matches!(self.phase, Phase::Turn(_)) {
            rows.extend(self.helper_words.child_said(child));
        }
        // A helper that says something in a later turn has a card of that turn: the count of the card before it is not this one's.
        if fresh {
            self.tell_left_out(child, 0, out);
        }
        self.tell_helper_rows(&session, rows, out);
        if let Some(count) = self.helper_words.child_left_out_news(child) {
            self.tell_left_out(child, count, out);
        }
    }

    /// What a Codex helper had open is told as rows: one of its own calls begins, and what it said before it is told before it.
    pub(super) fn child_words_said(&mut self, child: &str, out: &mut Vec<Out>) {
        let rows = self.helper_words.child_said(child);
        if let (Some(session), false) = (self.session.clone(), rows.is_empty()) {
            self.tell_helper_rows(&session, rows, out);
        }
    }

    /// A Codex helper is idle: what it had open is told as rows, and after them the last words that its card had no room for (the end of a flood is what a person came for), with the count of
    /// what was left out then, for the roster.
    pub(super) fn child_words_closed(&mut self, child: &str, out: &mut Vec<Out>) {
        let (rows, count) = self.helper_words.child_closed(child);
        if let (Some(session), false) = (self.session.clone(), rows.is_empty()) {
            self.tell_helper_rows(&session, rows, out);
        }
        if let Some(count) = count {
            self.tell_left_out(child, count, out);
        }
    }

    /// The turn is over: the words that Codex helpers had open are told, and the roster is told the whole count of what each left out.
    pub(super) fn child_words_over(&mut self, out: &mut Vec<Out>) {
        let (rows, counts) = self.helper_words.children_over();
        if let (Some(session), false) = (self.session.clone(), rows.is_empty()) {
            self.tell_helper_rows(&session, rows, out);
        }
        for (child, count) in counts {
            self.tell_left_out(&child, count, out);
        }
    }

    /// The roster is told the count of the words of a helper that its card left out, when that is a change.
    fn tell_left_out(&mut self, child: &str, count: u64, out: &mut Vec<Out>) {
        if self.chat.roster.words_left_out(child, count) {
            let items = self.chat.roster.agents().to_vec();
            self.window(out, chat::Event::Subagents { items });
        }
    }
}
