//! What a Thread says while an agent reaches for its server again.
//!
//! Devin tells a turn that lost its road to its server with `_cognition.ai/connection_retry`, once for each try: the number of the try and of how many (`attempt`, `maxAttempts`), whether it is
//! the stream that was cut (`isStreamRetry`, which says the same to a person) and the session it is of. After the last try the agent stops with `_cognition.ai/agent_stopped` and answers the prompt with
//! an error that says the connection was lost, which the Thread tells as it tells any failure (`thread_states`) and nothing here changes.
//!
//! The Thread says it once for each try, as the one calm line of its work (`Working`, as a compaction is told): `Reconnecting, attempt 2 of 5…` (`chat::reconnect`). The words are the turn's and are
//! put back to what the line said before when the agent's next word comes, whatever it is, or when the turn ends, so a try that worked leaves nothing behind. A notice that comes where no turn is open,
//! from another session than the open one, from another agent, while the turn is being stopped or while an earlier turn is replayed says nothing.

use super::*;
use crate::chat::reconnect::Reconnecting;

/// The notice that says an agent of Devin's tries again to reach its server.
pub(super) const RETRY: &str = "_cognition.ai/connection_retry";

/// What the engine keeps of the words of a reconnect while they stand in the window's line.
#[derive(Default)]
pub(super) struct Reconnect {
    held: Option<Held>,
}

struct Held {
    /// The words that the window was told for the try that stands.
    told: String,
    /// What its live line said before them: none where the engine had told it nothing of its own.
    before: Option<String>,
}

impl Engine {
    /// The agent said that it tries again to reach its server (`RETRY`): while a turn of the open session is at work the live line says so, once for each try.
    pub(super) fn learn_retry(&mut self, params: &Value, out: &mut Vec<Out>) {
        if !matches!(self.phase, Phase::Turn(_)) || self.is_replaying() || self.cancelling.is_some() {
            return;
        }
        if !self.vendor().is_some_and(|card| card.id == crate::vendors::VendorId::Devin) {
            return;
        }
        // A helper has a session of its own, and what it lives through is not what this line says of the Thread's agent.
        if text(params, "sessionId").is_none_or(|id| self.session.as_deref() != Some(id)) {
            return;
        }
        // The adapter is recovering this very turn. Even if it never emits
        // a chunk, it may already have handed the prompt to the server.
        self.again.provider_wait();
        // The adapter can report its own retry just after the RPC error.
        // Keep the delivery evidence, but do not revive the finished request's live line.
        if self.again.waiting.is_some() {
            return;
        }
        let number = |key: &str| params.get(key).and_then(Value::as_u64).and_then(|number| u32::try_from(number).ok());
        let words = Reconnecting::of_tries(number("attempt"), number("maxAttempts")).told();
        let standing = self.working_words().map(str::to_string);
        if standing.as_deref() == Some(words.as_str()) {
            return;
        }
        // What the line said before the first try is what it goes back to: the tries after it find the words of the one before and keep what that kept.
        let before = match &self.reconnect.held {
            Some(held) if standing.as_deref() == Some(held.told.as_str()) => held.before.clone(),
            _ => standing,
        };
        self.window_works(out, Some(words.clone()));
        self.reconnect.held = Some(Held { told: words, before });
    }

    /// The agent said or did something: if the line still has the words of a reconnect, it goes back to what it said before them. Words of the line that something else has put there
    /// since (a Stop, a compaction, a call that began) are no longer these, and are left alone.
    pub(super) fn reconnect_over(&mut self, out: &mut Vec<Out>) {
        let Some(held) = self.reconnect.held.take() else {
            return;
        };
        if self.working_words() == Some(held.told.as_str()) {
            self.window_works(out, held.before);
        }
    }

    /// A turn begins or ends, or the engine changes its phase otherwise: the words of a reconnect were of the turn before, and there is no line of it to put back.
    pub(super) fn reconnect_forgets(&mut self) {
        self.reconnect.held = None;
    }

    /// What the window's line was told last with `Working`.
    fn working_words(&self) -> Option<&str> {
        match &self.chat.working {
            Some(chat::Event::Working { doing, .. }) => doing.as_deref(),
            _ => None,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::acp::tests::{Talk, chatty, last_prompt, prompts_sent};

    #[test]
    fn only_a_reconnect_of_this_agents_live_session_blocks_outer_retry() {
        for (command, session, blocked) in [
            ("devin", "s1", true),
            ("devin", "helper", false),
            ("custom", "s1", false),
        ] {
            let command_line = if command == "devin" {
                crate::vendors::VendorId::Devin.spec().default_acp_command.unwrap()
            } else {
                "custom acp"
            };
            let mut talk = Talk::new(Options { command: command_line.split_whitespace().map(str::to_string).collect(), ..chatty() });
            talk.engine.tries_again_by(|| true, None);
            talk.up();
            talk.says(chat::Input::Say { text: "once".into(), files: Vec::new() });
            talk.settle();
            let id = last_prompt(&talk);
            talk.hears(json!({"jsonrpc":"2.0","method":RETRY,"params":{"sessionId":session,"attempt":1}}));
            talk.hears(json!({"jsonrpc":"2.0","id":id,"error":{"code":-32603,"message":"503 Service Unavailable"}}));
            assert_eq!(talk.engine.waits_to_retry(), !blocked, "{command} {session}");
            assert_eq!(prompts_sent(&talk), ["once"]);
            talk.later(std::time::Duration::from_secs(60));
            talk.ev(Ev::Tick);
            talk.settle();
            assert_eq!(prompts_sent(&talk).len(), if blocked { 1 } else { 2 }, "{command} {session}");
        }
    }

    #[test]
    fn provider_recovery_during_backoff_prevents_a_second_send() {
        let command_line = crate::vendors::VendorId::Devin.spec().default_acp_command.unwrap();
        let mut talk = Talk::new(Options { command: command_line.split_whitespace().map(str::to_string).collect(), ..chatty() });
        talk.engine.tries_again_by(|| true, None);
        talk.up();
        talk.says(chat::Input::Say { text: "once".into(), files: Vec::new() });
        talk.settle();
        let id = last_prompt(&talk);
        talk.hears(json!({"jsonrpc":"2.0","id":id,"error":{"code":-32603,"message":"503 Service Unavailable"}}));
        assert!(talk.engine.waits_to_retry());
        talk.hears(json!({"jsonrpc":"2.0","method":RETRY,"params":{"sessionId":"s1","attempt":1}}));
        talk.later(std::time::Duration::from_secs(60));
        talk.ev(Ev::Tick);
        talk.settle();
        assert!(!talk.engine.waits_to_retry());
        assert_eq!(prompts_sent(&talk), ["once"]);
        assert!(talk.engine.is_at_rest());
    }
}
