//! A command that dsh answered with nothing and whose effect it tells a moment later. dsh over its SDK runs `/goal` and `/permission` as commands of its own, and says what they did as events of the session (`goal/change`,
//! `permission/preset`), which may come after the answer to the command. A turn that began with a command and ended well with no word, thought or call is one that the agent answered with nothing (`said_nothing_to`); the
//! bridge says on the answer of a command like these that its effect is an update that may still come (`dsh_sdk::STATE_FOLLOWS`: the kinds of update that tell it). The turn ends as it always did, and the note waits:
//! - one of those updates ends the wait and nothing is said;
//! - so does a note of the error kind, a refusal that the agent tells after its answer (it said no, and that is an answer too);
//! - so does a message of the person's that begins a turn first (the person has gone on, and is not told that a command was silent), and an agent that is begun again;
//! - where `GRACE` is over and nothing came, the note is said once, as it was said at the end of the turn.
//!
//! An answer that does not say that its effect follows has its note at once, as it always had, and so has a program that ends with its first turn (`opts.once`), which has no later.
//! Nothing here ends a turn, holds one, or sends a message.

use super::*;

/// How long the note that a command was answered with nothing waits for the update that tells its effect. The server says the effect in one breath with its answer, in one order or the other, so a couple of seconds is a
/// wide bound; the note comes by the tick of the clock, which a Thread that counts time has every few tenths of a second (`ticks.rs`).
pub(in crate::acp) const GRACE: Duration = Duration::from_secs(2);

/// A command that was answered with nothing and whose effect is waited for.
#[derive(Debug)]
pub(super) struct Late {
    /// The command's name, as the note says it.
    command: String,
    /// The kinds of update that tell its effect.
    kinds: Vec<String>,
    /// When the wait is over.
    until: Duration,
}

impl Engine {
    /// A turn that began with `command` ended well with nothing said: the note that the agent answered nothing is said now, or, where the answer says that the effect of the command is told by updates that may follow it, when
    /// the wait for them is over.
    pub(super) fn answered_nothing_to(&mut self, command: &str, result: &Result<Value, Failure>, out: &mut Vec<Out>) {
        let named = result.as_ref().ok().and_then(|answer| answer.get(crate::acp::dsh_sdk::STATE_FOLLOWS)).and_then(Value::as_array);
        let kinds: Vec<String> = named.into_iter().flatten().filter_map(Value::as_str).map(str::to_string).collect();
        if kinds.is_empty() || self.opts.once {
            return self.said_nothing_to(command, out);
        }
        self.late_state = Some(Late { command: command.to_string(), kinds, until: self.now + GRACE });
    }

    /// The agent said an update of the session. One of the kinds that tell the effect of the command that waits ends the wait, and so does a note of the error kind: the command did not take after all (`dsh_sdk`), which is an
    /// answer of the agent's too. What another session says is not the command's.
    pub(super) fn late_heard(&mut self, params: &Value, update: &Value) {
        let Some(late) = self.late_state.as_ref() else { return };
        if let (Some(mine), Some(theirs)) = (self.session.as_deref(), text(params, "sessionId"))
            && mine != theirs
        {
            return;
        }
        let kind = text(update, "sessionUpdate").unwrap_or_default();
        let refused = kind == "notice" && text(update, "level") == Some("error");
        if refused || late.kinds.iter().any(|named| named == kind) {
            self.late_state = None;
        }
    }

    /// A tick: the note is said when the wait is over and none of the updates came.
    pub(super) fn late_tick(&mut self, out: &mut Vec<Out>) {
        if self.late_state.as_ref().is_none_or(|late| self.now < late.until) {
            return;
        }
        if let Some(late) = self.late_state.take() {
            self.said_nothing_to(&late.command, out);
        }
    }

    /// A turn begins, or the agent is begun again: what waited is let go of, unsaid.
    pub(super) fn late_over(&mut self) {
        self.late_state = None;
    }
}
