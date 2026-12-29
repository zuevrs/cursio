//! The words of a helper that its agent tells as chunks: Cursor Agent runs a helper as a session of its own on the one connection and says what it thinks and says as `agent_thought_chunk` and
//! `agent_message_chunk` of that session, and OpenCode 2 tells the same on the session of the turn, each update marked with the helper's session (`child::helper_session_of`). Both were left out: the
//! card of the helper showed its calls and none of its words, so a person could not read what a helper did in full. They are the rows of the card now, of the kinds that omp's and Claude Code's helpers have
//! (`omp_helper::Words`), so that they are kept, cut and bounded as those are.
//!
//! A chunk is added to the block that the helper is saying; the block is rows when another message or kind begins, when the helper makes a call (the words that stood before a call are told before it),
//! when the helper ends, and at the end of the turn for a helper that has no end of its own to be told.

use super::*;

impl Engine {
    /// The call that is the card of helper `session`: the one that was named to it (`Transcript::helper_call`), or the call that the roster's row of it says began it. A helper that its agent told in the
    /// standard form of subagent sessions (`subagent_update`, dsh's over its SDK) was begun by no call that the Thread has: its card is the one that its announcement made, under the helper's own session id.
    fn helper_card(&self, session: &str) -> Option<String> {
        self.transcript
            .helper_call(session)
            .map(str::to_string)
            .or_else(|| self.chat.roster.agents().iter().find(|agent| agent.id == session).and_then(|agent| agent.parent_call.clone()))
            .filter(|call| !call.trim().is_empty())
            .or_else(|| (self.transcript.tools.contains_key(session) && self.chat.roster.agents().iter().any(|agent| agent.id == session)).then(|| session.to_string()))
    }

    /// The brief that a helper's own session opens with says which call began the helper (`_meta.taskCallId`): that call is the helper's card, so that its words and its steps go there while the call
    /// still waits for it.
    pub(super) fn helper_brief(&mut self, session: &str, update: &Value) {
        if let Some(call) = update.get("_meta").and_then(|meta| text(meta, "taskCallId")).map(str::trim).filter(|call| !call.is_empty()) {
            self.transcript.name_helper_call(session, call);
        }
    }

    /// A piece of what helper `session` says or thinks, as its own frames tell it (`agent_message_chunk`, `agent_thought_chunk`). It is kept until its block is over and then told as rows of the helper's
    /// card; a helper that has no card yet leaves its words out, as every helper did.
    pub(super) fn helper_chunk(&mut self, session: &str, update: &Value, out: &mut Vec<Out>) {
        let Some(card) = self.helper_card(session) else { return };
        let delta = update.get("content").and_then(|content| text(content, "text")).unwrap_or_default();
        if delta.is_empty() {
            return;
        }
        let thought = text(update, "sessionUpdate") == Some("agent_thought_chunk");
        let message = text(update, "messageId").map(str::trim).filter(|id| !id.is_empty());
        let rows = self.helper_words.chunk(session, &card, thought, message, delta);
        self.tell_helper_rows_of_words(rows, out);
    }

    /// What helper `session` was saying is said: it is rows of its card. A call of its own begins, or it ends.
    pub(super) fn helper_said(&mut self, session: &str, out: &mut Vec<Out>) {
        let Some(card) = self.helper_card(session) else { return };
        let rows = self.helper_words.end(session, &card);
        self.tell_helper_rows_of_words(rows, out);
    }

    /// Every helper that is still saying something has it said: the turn is over, and a helper that no frame ends would never have its last block told.
    pub(super) fn helpers_said(&mut self, out: &mut Vec<Out>) {
        for session in self.helper_words.saying() {
            self.helper_said(&session, out);
        }
    }

    /// The rows are updates of the Thread's own session, as everything that is told of a helper's card is.
    fn tell_helper_rows_of_words(&mut self, rows: Vec<Value>, out: &mut Vec<Out>) {
        if rows.is_empty() {
            return;
        }
        let Some(session) = self.session.clone() else { return };
        self.tell_helper_rows(&session, rows, out);
    }
}
