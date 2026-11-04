//! What a person is told when a turn fails, for the failures that no JSON-RPC error carries in words (`fix184`).
//!
//! The Thread reads the state of a failed turn from the WORDS that the engine puts under `Done` (`chat_states::plain_error`: signed out, a
//! limit, a model that is gone), so a failure that is told with the right lead in front reaches the right state with no change of the window.
//! This file is where the engine finds a failure that the agent did not report as one, and the one place that words a failure by its cause
//! (`FailureCause::lead`), so that two arms of `turns.rs` never word the same cause two ways.

use super::*;
use crate::vendors::FailureCause;

impl Engine {
    /// A turn that the agent ended WELL (`end_turn`) after it said nothing but a failure is a failed turn: its card knows the sentences that its
    /// agent says as a reply when it fails (`VendorAcpQuirks::failure_in_answer`, Cursor Agent's `Please sign in to continue`), and a green
    /// `Done` under the failure is a lie that the person only finds out by reading the answer (b738). The sentence stays in the Thread as the
    /// agent said it, and the turn's own line is the failure's.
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
        Err(Failure { code: INTERNAL_ERROR, message: self.cause_words(said.cause, &said.said), data: None })
    }

    /// What the agent said of a failure, with the lead of its cause in front of it where the cause is known: the words that the window reads
    /// its state from, and the words that stay behind `more` in the line of the failure.
    pub(super) fn cause_words(&self, cause: Option<FailureCause>, said: &str) -> String {
        match cause {
            Some(cause) => format!("{}: {said}", cause.lead(&self.who)),
            None => said.to_string(),
        }
    }
}
