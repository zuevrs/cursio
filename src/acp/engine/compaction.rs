//! An agent that compacts its context by itself while no turn is open (b446, fix148, b481).
//!
//! omp and Pi compact a full context on their own, omp right after it ended a turn. A prompt that comes to Pi then is refused: bb #6420 lost
//! the message and ended the Thread in an error. What is said while it compacts waits in the queue, where it already waits behind a turn,
//! and goes once, when the agent says that the compaction is over. The compaction may begin a moment before the turn is answered (the agent
//! says so and then ends the turn with the compaction still going on): it is waited for from the moment it begins, and the end of the turn
//! does not end the wait (b481). The wait has an end of its own, for an agent may never say so.

use super::*;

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
            }
            Stage::Ended => self.compaction_over(out),
            Stage::Began | Stage::Other => {}
        }
    }

    /// Whether what is said now has to wait, because the agent compacts by itself and would refuse it.
    pub(super) fn waits_for_compaction(&self) -> bool {
        self.self_compacting.is_some()
    }

    /// The wait is over: what was said goes, as the next turn. Nothing happens when no wait was on, or a turn is at work (it ends in its own way).
    fn compaction_over(&mut self, out: &mut Vec<Out>) {
        if self.self_compacting.take().is_some() && self.phase == Phase::Idle && !self.queue.is_empty() {
            self.next(out);
        }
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
