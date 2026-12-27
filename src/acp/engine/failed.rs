//! What a person is told when a turn fails, for the failures that no JSON-RPC error carries in words (`fix184`).
//!
//! The Thread reads the state of a failed turn from the WORDS that the engine puts under `Done` (`chat_states::plain_error`: signed out, a
//! limit, a model that is gone), so a failure that is told with the right lead in front reaches the right state with no change of the window.
//! This file is where the engine finds a failure that the agent did not report as one, and the one place that words a failure by its cause
//! (`FailureCause::lead`), so that two arms of `turns.rs` never word the same cause two ways.

use super::*;
use crate::vendors::{AdapterLine, FailureCause};

/// What the engine keeps of its agent's adapter's own lines (`VendorAcpQuirks::adapter_line`).
#[derive(Default)]
pub(super) struct Adapter {
    /// The adapter said that its tries were over (pi-acp's `Retry finished, resuming.`) and nothing has come after it: a turn that the agent
    /// ends well now is a turn whose answer never came. Whatever the agent does after the line clears it (`note_what_agent_did`), and so does
    /// the end of every turn.
    pub(super) tries_over: bool,
    /// The lines that the adapter told of its start in its answer to `session/new` (`VendorAcpQuirks::startup_info`), until the chunk that says
    /// them again has come: that one chunk is taken, whole, and told to nobody, and the same words said later are the agent's. Anything in a
    /// turn lets it go.
    pub(super) startup: Option<String>,
}

impl Engine {
    /// The result of a turn, with a failure in it where the agent ended the turn WELL and the turn was none: what it said was only a failure
    /// (`failure_said_as_answer`), or its adapter said that its tries were over and nothing came after (`tries_ran_out`). Every result that
    /// is not a good end is given back as it was.
    pub(super) fn ended_in_failure(&mut self, result: Result<Value, Failure>) -> Result<Value, Failure> {
        let tries_over = std::mem::take(&mut self.adapter.tries_over);
        let result = self.failure_said_as_answer(result);
        let result = self.failure_named_by_answer(result);
        let result = self.failure_refused_by_provider(result);
        if tries_over { self.tries_ran_out(result) } else { result }
    }

    /// A turn that failed as the agent's provider refusing the request, in a field that its card reads (`VendorAcpQuirks::provider_refusal`: OpenCode 2.4.5's `provider.free-limit`), fails with the agent's own
    /// sentence told as the words of its log were (`own_log::told`), so that the Thread says it whole with the ways out of a refusal, and not as a plan limit with the code's name in front of it. The agent's name is
    /// the card's, as the log's words have it. Every result that is not such a failure is given back as it was.
    fn failure_refused_by_provider(&self, result: Result<Value, Failure>) -> Result<Value, Failure> {
        let Err(failure) = &result else {
            return result;
        };
        let Some(card) = self.vendor() else {
            return result;
        };
        let Some(words) = failure.data.as_ref().and_then(|data| card.acp_quirks.provider_refusal(data, &failure.said())) else {
            return result;
        };
        Err(Failure { code: failure.code, message: crate::vendors::own_log::told(card.display_name, &words), data: None })
    }

    /// A turn that failed in words that name no cause, after the agent said the cause as its answer (`VendorAcpQuirks::failure_named_in_answer`: Hermes Agent with no provider says so and then fails the prompt as
    /// `Internal error (admitted_turn_failed)`), fails with the agent's own line, so that the turn is read by the cause that the line says and not as a fault. The line stays in the Thread as the agent said it.
    /// Every result that is not such a failure is given back as it was.
    fn failure_named_by_answer(&self, result: Result<Value, Failure>) -> Result<Value, Failure> {
        let Err(failure) = &result else {
            return result;
        };
        let Some(line) = self.vendor().and_then(|card| card.acp_quirks.failure_named_in_answer(&failure.said(), self.transcript.answer())) else {
            return result;
        };
        Err(Failure { code: failure.code, message: line, data: None })
    }

    /// A turn that the agent ended well after it said only that it failed is a failed turn: its card knows the sentences that its agent says as
    /// a reply when it fails (`VendorAcpQuirks::failure_in_answer`, Cursor Agent's `Please sign in to continue`), and a green `Done` under the
    /// failure is a lie that the person only finds out by reading the answer (b738). The sentence stays in the Thread as the agent said it,
    /// and the turn's own line is the failure's.
    /// What is not an answer of one sentence whole, and every result that is not a good end, is given back as it was.
    pub(super) fn failure_said_as_answer(&self, result: Result<Value, Failure>) -> Result<Value, Failure> {
        let Ok(value) = &result else {
            return result;
        };
        if text(value, "stopReason").unwrap_or("end_turn") != "end_turn" {
            return result;
        }
        let Some(said) = self.vendor().and_then(|card| card.acp_quirks.failure_in_answer(self.transcript.answer())) else {
            return result;
        };
        let code = if said.cause == Some(FailureCause::SignedOut) { AUTH_REQUIRED } else { INTERNAL_ERROR };
        Err(Failure { code, message: self.cause_words(said.cause, &said.said), data: None })
    }

    /// A turn that ended well after the adapter said that its tries were over, with nothing of the agent's after it, is a turn that did not
    /// finish: pi-acp drops the words of the failure that its tries were for, says `Retry finished, resuming.` whether they won or not, and
    /// answers `end_turn`, so that the turn ended green and Done with an empty answer (b739). A turn that was stopped is stopped.
    fn tries_ran_out(&self, result: Result<Value, Failure>) -> Result<Value, Failure> {
        let Ok(value) = &result else {
            return result;
        };
        if text(value, "stopReason").unwrap_or("end_turn") != "end_turn" {
            return result;
        }
        let who = if self.who.trim().is_empty() { "the agent" } else { self.who.trim() };
        Err(Failure { code: INTERNAL_ERROR, message: format!("The answer did not come after {who} tried again"), data: None })
    }

    /// A chunk of the answer that is the adapter's own words about its work is no part of the answer: its start, said once more as a chunk
    /// before the first turn (`startup_info`), is taken and told as nothing, and its lines in a turn (`VendorAcpQuirks::adapter_line`) are notes
    /// of the Thread, of which the one that ends its tries is kept for the end of the turn (`tries_ran_out`). True where the chunk was taken.
    /// Only the card of the agent that is here is asked: another agent's words that are the same are its answer.
    pub(super) fn adapter_chunk(&mut self, update: &Value, out: &mut Vec<Out>) -> bool {
        let Some(words) = update.get("content").and_then(|content| text(content, "text")) else {
            return false;
        };
        if !matches!(self.phase, Phase::Turn(_)) {
            if self.adapter.startup.as_deref().is_some_and(|kept| kept == words.trim()) {
                // What the adapter prints at its start (its version and the paths of the skills and extensions it loaded, in raw Markdown) stood where
                // the first message goes, and a person who opens a Thread asked for none of it: b745 made it one quiet note and the owner's word of
                // 2026-11-15 took the note out. It is taken ONCE, so that it is never the first answer text and the same words said again later are
                // the agent's. The record of the wire (`CURSIO_ACP_LOG`) still has the words as the agent said them.
                self.adapter.startup = None;
                return true;
            }
            return false;
        }
        self.adapter.startup = None;
        let Some(line) = self.vendor().and_then(|card| card.acp_quirks.adapter_line(words)) else {
            return false;
        };
        match line {
            AdapterLine::Note(line) => self.adapter_note(line, false, out),
            AdapterLine::TriesOver(line) => {
                self.adapter.tries_over = true;
                self.adapter_note(line, false, out);
            }
        }
        true
    }

    /// A note that the adapter makes with the agent's voice: one row of the Thread, counted as the agent's own notes are (`agent_note`), and a quiet
    /// line on the screen of the engine (the first line, when there are more).
    pub(super) fn adapter_note(&mut self, text: String, bad: bool, out: &mut Vec<Out>) {
        let first = text.lines().next().unwrap_or_default();
        let shown = self.look.dim(&format!("  \u{b7} {}", cut(first, self.room())));
        self.note(out, &shown);
        self.agent_note(text, bad, out);
    }

    /// What a failed prompt was, by what the failure says in fields and not in words (b746): ACP's own `Authentication required` is the signed-out
    /// cause for every agent, and the card of the agent that is here reads the rest of its `data` (Claude Code's `errorKind`, Codex's
    /// `codexErrorInfo`, omp's `httpStatus`). `None` where nothing is said that the card knows: the words are read then, as they always were.
    pub(super) fn cause_of(&self, failure: &Failure) -> Option<FailureCause> {
        // The block page of an edge network is no refusal of the person, whatever the agent calls it (Claude Code says `Failed to authenticate` for it): signing in changes nothing, so it is not
        // told as a sign-in, and its words are read as they are (`retry::is_edge_refusal`).
        self.cause_said(failure).filter(|cause| *cause != FailureCause::SignedOut || !retry::is_edge_refusal(failure))
    }

    /// What the failure says its cause is, by the code, the words and the fields of the agent (`cause_of`).
    fn cause_said(&self, failure: &Failure) -> Option<FailureCause> {
        if failure.wants_signing_in() || self.expired_session_message(failure) {
            return Some(FailureCause::SignedOut);
        }
        // An agent that says a sign-in that was never made in words alone (dsh with no key for its route) is read by its own card, and no other agent is read by those words.
        if self.vendor().is_some_and(|card| card.acp_quirks.says_signed_out(&failure.said())) {
            return Some(FailureCause::SignedOut);
        }
        let data = failure.data.as_ref()?;
        self.vendor()?.acp_quirks.failure_cause(failure.code, data)
    }

    pub(super) fn expired_login(&self, failure: &Failure) -> bool {
        self.cause_of(failure) == Some(FailureCause::SignedOut)
            || crate::vendors::is_signed_out_error(failure.code, failure.data.as_ref())
    }

    /// Check before busy and transport retries. A signed-out response can
    /// contain an incidental retry hint, even after the agent did some work.
    pub(super) fn retry_unless_signed_out(&mut self, result: Result<Value, Failure>, out: &mut Vec<Out>) -> Option<Result<Value, Failure>> {
        // A JSON-RPC envelope can arrive without a prompt receipt. Do not
        // let the default end_turn release the queue or retry an accepted send.
        // Leave conflicting replies during backoff to try_again.
        if self.again.waiting.is_none() && self.again.sent_words().is_some() && self.cancelling.is_none()
            && let Ok(value) = &result
            && (text(value, "stopReason").is_none_or(|reason| reason.trim().is_empty())
                || !self.matches_live_turn(value))
        {
            self.again.finish();
            return Some(Err(Failure {
                code: INTERNAL_ERROR,
                message: tr!("The reply may be incomplete. Check this Thread before sending again.").to_string(),
                data: None,
            }));
        }
        // During backoff let try_again discard duplicate replies before interpreting their errors.
        if self.again.waiting.is_none() && result.as_ref().is_err_and(|failure| self.expired_login(failure)) {
            self.again.finish();
            return Some(result);
        }
        self.try_again(result, out)
    }

    /// Preserve the lead that the Thread uses to offer the right recovery.
    pub(super) fn cause_words(&self, cause: Option<FailureCause>, said: &str) -> String {
        // Preserve the protocol's standard challenge. Other details can include
        // response bodies, account identifiers or authorization URLs.
        if cause == Some(FailureCause::SignedOut) && said != "Authentication required" {
            let lead = FailureCause::SignedOut.lead(&self.who).unwrap_or_default();
            return format!("{lead}: {}", tr!("Sign in again, then review your message before retrying."));
        }
        match cause.and_then(|cause| cause.lead(&self.who)) {
            Some(_) if is_led(&self.who, said) => said.to_string(),
            Some(lead) => format!("{lead}: {said}"),
            None => said.to_string(),
        }
    }
}

/// Whether `said` begins with the lead of some cause of the agent `who` and the colon after it: `cause_words` has worded it already.
fn is_led(who: &str, said: &str) -> bool {
    use FailureCause::*;
    // Every cause is named here, the one with no lead too, so that a cause that is added has to be looked at.
    [SignedOut, RateLimit, PlanLimit, ModelGone, ServiceBusy, ConnectionLost, BadRequest]
        .into_iter()
        .filter_map(|cause| cause.lead(who))
        .any(|lead| said.strip_prefix(lead.as_str()).is_some_and(|rest| rest.starts_with(": ")))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_busy_hint_cannot_hide_a_prompt_login_challenge() {
        use crate::acp::tests::{Talk, chatty, last_prompt, prompts_sent};
        let mut talk = Talk::new(chatty());
        talk.up();
        talk.heard();
        talk.says(chat::Input::Say { text: "inspect".into(), files: Vec::new() });
        talk.settle();
        let id = last_prompt(&talk);
        talk.hears(json!({"jsonrpc":"2.0", "id":id, "error":{
            "code":AUTH_REQUIRED, "message":"Access expired", "data":{"reason":"session_busy"}
        }}));
        let events = talk.heard();
        let action = events.iter().find_map(|event| match event {
            chat::Event::Done { words, .. } => crate::thread_states::plain_error(words).action,
            _ => None,
        });
        assert_eq!(action, Some(crate::thread_states::Action::SignIn));
        assert!(!talk.engine.waits_to_retry());
        assert_eq!(prompts_sent(&talk).len(), 1);
    }

    #[test]
    fn expired_prompts_never_retry_or_flush_the_follow_up() {
        use crate::acp::tests::{Talk, chatty, last_prompt, prompts_sent};
        for agent in ["claude-agent-acp", "@agentclientprotocol/codex-acp", "pi-acp", "custom"] {
            let mut talk = Talk::new(Options { command: vec!["npx".into(), "-y".into(), agent.into()], ..chatty() });
            talk.engine.tries_again_by(|| true, None);
            talk.up();
            talk.heard();
            for text in ["first", "next"] {
                talk.says(chat::Input::Say { text: text.into(), files: Vec::new() });
                talk.settle();
            }
            let id = last_prompt(&talk);
            talk.hears(json!({"jsonrpc":"2.0", "id":id, "error":{"code":-32000, "message":"Authentication required: synthetic-private-detail"}}));
            let events = talk.heard();
            assert!(events.iter().any(|event| matches!(event, chat::Event::QueueDropped { texts, .. } if texts.iter().any(|text| text == "next"))));
            assert!(!format!("{events:?}").contains("synthetic-private-detail"));
            assert_eq!(prompts_sent(&talk).len(), 1);
            assert!(talk.engine.phase == Phase::Idle);
        }
    }

    #[test]
    fn words_that_begin_with_the_lead_of_any_cause_and_its_colon_are_led_and_no_other_words_are() {
        for led in [
            "Codex is not signed in: unexpected status 401",
            "Codex hit a rate limit: later",
            "Codex hit its plan limit: later",
            "Codex says the model is not available: x",
            "Codex's service is overloaded: x",
            "Codex's connection failed: x",
        ] {
            assert!(is_led("Codex", led), "{led}");
        }
        for plain in [
            "unexpected status 401 Unauthorized",
            "Codex hit a rate limited road",
            "Codex hit a rate limit",
            "Codex hit a rate limit, then stopped",
            "codex hit a rate limit: later",
            "Cursor hit a rate limit: later",
            " Codex hit a rate limit: later",
            "",
        ] {
            assert!(!is_led("Codex", plain), "{plain:?}");
        }
        // An agent with no name is `The agent`, as the lead says it.
        assert!(is_led("", "The agent hit its plan limit: x"));
        assert!(is_led("  ", "The agent hit its plan limit: x"));
        assert!(!is_led("", "Codex hit its plan limit: x"));
    }
}

#[cfg(test)]
mod confirmation_tests {
    use super::*;
    use crate::acp::tests::{Talk, chatty, last_prompt, prompts_sent, said};

    #[test]
    fn a_partial_answer_without_confirmation_keeps_the_follow_up_for_review() {
        for result in [
            json!({}), json!(null), json!({"stopReason":"  "}), json!({"stopReason":true}),
            json!({"stopReason":"end_turn","sessionId":"s2"}),
            json!({"stopReason":"end_turn","turnId":"previous"}),
            json!({"stopReason":"end_turn","turnId":null}),
        ] {
            let mut talk = Talk::new(chatty());
            talk.engine.tries_again_by(|| true, None);
            talk.up();
            for text in ["inspect", "later"] {
                talk.says(chat::Input::Say { text: text.into(), files: Vec::new() });
                talk.settle();
            }
            let id = last_prompt(&talk);
            let mut chunk = said("intermediate");
            chunk["turnId"] = json!("current");
            talk.update(chunk);
            talk.hears(json!({"jsonrpc":"2.0","id":id,"result":result}));
            talk.hears(json!({"jsonrpc":"2.0","id":id,"result":{"stopReason":"end_turn"}}));
            let events = talk.heard();
            assert!(events.iter().any(|event| matches!(event, chat::Event::Said { text, .. } if text == "intermediate")));
            assert_eq!(events.iter().filter(|event| matches!(event, chat::Event::Done { .. })).count(), 1);
            assert!(events.iter().any(|event| matches!(event, chat::Event::Done { how: chat::How::Failed, .. })));
            assert_eq!(prompts_sent(&talk), ["inspect"]);
            assert_eq!(talk.engine.queued_words(), ["later"]);
            assert!(!talk.engine.waits_to_retry());
            assert!(talk.engine.is_at_rest());
        }
    }
}
