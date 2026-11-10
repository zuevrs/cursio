//! An agent that compacts its context by itself while no turn is open (b446, fix148, b481).
//!
//! omp and Pi compact a full context on their own, omp right after it ended a turn. A prompt that comes to Pi then is refused: bb #6420 lost
//! the message and ended the Thread in an error. What is said while it compacts waits in the queue, where it already waits behind a turn,
//! and goes once, when the agent says that the compaction is over. The compaction may begin a moment before the turn is answered (the agent
//! says so and then ends the turn with the compaction still going on): it is waited for from the moment it begins, and the end of the turn
//! does not end the wait (b481). The wait has an end of its own, for an agent may never say so.
//!
//! Claude Code's adapter does it too, since 0.101.0 (build224): 54 minutes after the last answer of a session whose context holds 200,000 tokens or
//! more, it sends `/compact` itself through its own prompt path, so the compaction is a turn of its own that `session/cancel` ends, and the adapter says
//! its beginning and its end. For an agent whose card says so (`VendorAcpQuirks::idle_compaction_is_work`) the Thread shows that as work, the live
//! line and the pill, from the first of the two to the last, and its Stop gives the compaction up and the words that wait back to the field, as the
//! Stop of a turn does. Nothing is told of it to the rail (a tab that works and then is done would say it finished): it is no turn, and no row says
//! more than the one note of its end.

use super::*;

/// What the live line says of it, as it says it of a compaction that is inside a turn.
pub(super) const COMPACTING: &str = "Compacting context\u{2026}";

/// What the Thread was told of a compaction that no turn of ours holds (`Engine::compaction_shown`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Shown {
    /// Nothing: no such compaction is on, or the agent's card does not tell it as work.
    Nothing,
    /// As work, with a Stop that gives it up.
    Working,
    /// As work that is given up: the Stop was pressed and the agent has not said the end yet.
    Stopping,
}

/// What a `compaction_update` says of the compaction it is about.
enum Stage {
    /// It is at work.
    Began,
    /// It is over: it finished, failed, was cancelled, or was left undone.
    Ended,
    /// A status that is not told apart (the protocol leaves room for custom ones): nothing waits for it, and it ends nothing.
    Other,
}

impl Stage {
    fn of(status: &str) -> Stage {
        match status.trim().to_ascii_lowercase().as_str() {
            "in_progress" | "started" | "running" | "compacting" => Stage::Began,
            "completed" | "done" | "failed" | "error" | "cancelled" | "canceled" | "aborted" | "skipped" | "stopped" => Stage::Ended,
            _ => Stage::Other,
        }
    }
}

impl Engine {
    /// The agent said a compaction of its own is at the stage that `status` names. One that begins when nothing is being done is waited for,
    /// and so is one that begins inside a turn of the agent's own (it ends the turn and goes on compacting: the turn's end is not the end of
    /// it); the compaction that the person asked for with `/compact` is the turn itself and is over when the turn is. Any end of a compaction
    /// lets what waited go.
    pub(super) fn compaction_said(&mut self, status: &str, out: &mut Vec<Out>) {
        if matches!(Stage::of(status), Stage::Began) {
            self.compaction_failure_told = false;
        }
        match Stage::of(status) {
            Stage::Began if self.phase == Phase::Idle || (matches!(self.phase, Phase::Turn(_)) && !self.compacting) => {
                self.self_compacting = Some(self.now);
                self.compaction_shows(out);
            }
            Stage::Ended => self.compaction_over(out),
            Stage::Began | Stage::Other => {}
        }
    }

    /// A compaction that begins when no turn is open is work to show, for an agent whose card says that its own is one: the Thread says Working, with
    /// the Stop that gives it up. Said once, at its first word. Not for what a session loads again from its past (that is history, and its end is
    /// said as well), not for a compaction inside a turn (the turn's own work is shown, and the line of it is `updates.rs`), and not at the terminal's
    /// own screen, which has no live line and no pill.
    fn compaction_shows(&mut self, out: &mut Vec<Out>) {
        if self.compaction_shown != Shown::Nothing || self.phase != Phase::Idle || self.is_replaying() || !self.chat.on {
            return;
        }
        if !self.vendor().is_some_and(|vendor| vendor.acp_quirks.idle_compaction_is_work()) {
            return;
        }
        self.compaction_shown = Shown::Working;
        // The seconds of the live line are counted from here, and not from the turn that ended long ago.
        self.turn_began = self.now;
        self.window_works(out, Some(COMPACTING.to_string()));
    }

    /// Whether what is said now has to wait, because the agent compacts by itself and would refuse it.
    pub(super) fn waits_for_compaction(&self) -> bool {
        self.self_compacting.is_some()
    }

    /// The wait is over: the work that was shown for it goes, and what was said goes, as the next turn. Nothing happens when no wait was on, or a
    /// turn is at work (it ends in its own way).
    fn compaction_over(&mut self, out: &mut Vec<Out>) {
        let waited = self.self_compacting.take().is_some();
        // First, so that the work of the turn that the next message begins is not taken away with it.
        if std::mem::replace(&mut self.compaction_shown, Shown::Nothing) != Shown::Nothing {
            self.window(out, chat::Event::WorkOver);
        }
        if waited && self.phase == Phase::Idle && !self.queue.is_empty() {
            self.next(out);
        }
    }

    /// The Stop of a Thread that shows a compaction as work asks the agent to give it up (`session/cancel`: the adapter runs its own compaction as a turn,
    /// which a cancel ends) and gives the words that wait back to the field, as the Stop of a turn does. The work stays on, as `Cancelling`, until
    /// the agent says the end of the compaction, or for `SELF_COMPACTION_WITHIN` (`compaction_tick`); a second Stop asks nothing more. False where no such
    /// compaction is shown: the Stop is then another one's (`goal.rs`).
    pub(super) fn stop_compaction(&mut self, out: &mut Vec<Out>) -> bool {
        match self.compaction_shown {
            Shown::Nothing => return false,
            Shown::Stopping => return true,
            Shown::Working => {}
        }
        self.compaction_shown = Shown::Stopping;
        if let Some(session) = &self.session {
            out.push(Out::Agent(notice("session/cancel", json!({"sessionId": session}))));
        }
        self.window_works(out, Some(chat::CANCELLING.to_string()));
        let dropped = self.drop_queue_to_composer(out);
        self.dropped_note(dropped, out);
        true
    }

    /// The person pressed "Send now" on a message that waits: it goes, whatever the agent does.
    pub(super) fn compaction_given_up(&mut self) {
        self.self_compacting = None;
    }

    /// An agent that said it compacts and has not said more for `SELF_COMPACTION_WITHIN` is not waited for any longer.
    pub(super) fn compaction_tick(&mut self, out: &mut Vec<Out>) {
        if let Some(since) = self.self_compacting
            && self.now.saturating_sub(since) > SELF_COMPACTION_WITHIN
        {
            self.compaction_over(out);
        }
    }
}
