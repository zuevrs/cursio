//! What a close of a Thread says to its agent before the agent is ended. The agent of a card that says `commands_end_only_by_cancel` (Hermes Agent) runs the commands of its tools where nothing of Cursio's
//! looks, so ending the agent, its group and everything under it leaves them running (the real check of 2026-12-09: `sleep 301` stayed after the Thread was closed with it at work), and the one thing that ends them
//! is the agent's own Stop. A Thread that is closed while such an agent has a turn at work says `session/cancel` first and gives the agent a moment before it ends it (`acp::close_cancel`).
//!
//! This is the engine's half: it is the one that knows whether a turn is at work, which card the agent has and which session it is in. What is said, and the wait, are the program's (`cli`), which is told this line
//! after every step, because the handler of a signal that closes the Thread cannot ask an engine anything.

use super::*;

impl Engine {
    /// The line that a close of this Thread says to the agent first, or none. It is none for a Thread with no turn at work (a quiet one is closed with no wait and no word, as it always was), for an agent whose card
    /// does not say that only its Stop ends its commands (the others are found under them and ended with them, `command_groups.rs`), and while there is no session to name.
    pub(in crate::acp) fn close_cancel(&self) -> Option<String> {
        if !matches!(self.phase, Phase::Turn(_)) || !self.vendor()?.acp_quirks.commands_end_only_by_cancel() {
            return None;
        }
        let session = self.session.as_ref()?;
        Some(notice("session/cancel", json!({"sessionId": session})))
    }
}
