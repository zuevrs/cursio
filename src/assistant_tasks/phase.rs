//! Where a task stands, how it ended, and why it stopped where it did.
//!
//! The seven places are the whole of what a task can be, and the moves between them are a table (`Phase::can_go`) that every change asks before it is written, so that a task that has ended
//! runs again only when a follow-up takes it up (the one move out of `Ended`), and one that is not sure what became of it is never started a second time by a move that nobody chose.

use serde::{Deserialize, Serialize};

/// Where a task stands.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Phase {
    /// Written down with what it would do. Nobody has said yes and nothing runs.
    Proposed,
    /// Said yes to and not started: either it has not been tried yet, or a try was refused for a reason that is told (`Operation::note`) and nothing was started by it.
    Waiting,
    /// Its Thread is working.
    Running,
    /// Its Thread asked a question that has to be answered before it goes on.
    NeedsAnswer,
    /// Its Thread was stopped or is gone, with what it did kept: it can be gone on with.
    Interrupted,
    /// Over for now; `Outcome` says how. A task that was started and ended may be taken up again by a follow-up, which is the only way out of this place.
    Ended,
    /// Something was sent (a start, a stop, a follow-up) and what became of it cannot be proven. Nothing is sent again until a person says what became of it.
    Uncertain,
}

impl Phase {
    /// Every place, in the order that a task passes through them.
    #[cfg(any(test, not(feature = "gui")))]
    pub const ALL: [Phase; 7] = [Phase::Proposed, Phase::Waiting, Phase::Running, Phase::NeedsAnswer, Phase::Interrupted, Phase::Ended, Phase::Uncertain];

    /// Whether a task may move from this place to `to`. Staying where it is is no move.
    pub fn can_go(self, to: Phase) -> bool {
        use Phase::*;
        matches!(
            (self, to),
            (Proposed, Waiting | Ended)
                | (Waiting, Running | Uncertain | Ended)
                | (Running, NeedsAnswer | Interrupted | Ended | Uncertain)
                | (NeedsAnswer, Running | Interrupted | Ended | Uncertain)
                | (Interrupted, Running | Ended | Uncertain)
                | (Uncertain, Waiting | Running | Interrupted | Ended)
                | (Ended, Running)
        )
    }

    /// Whether the task is over.
    pub fn is_ended(self) -> bool {
        self == Phase::Ended
    }

    /// The place in a few plain words, as a list of tasks says it.
    pub fn words(self) -> &'static str {
        match self {
            Phase::Proposed => "waiting for a yes",
            Phase::Waiting => "ready to start",
            Phase::Running => "running",
            Phase::NeedsAnswer => "needs an answer",
            Phase::Interrupted => "interrupted",
            Phase::Ended => "ended",
            Phase::Uncertain => "not sure what became of it",
        }
    }
}

/// How a task that has ended ended.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Outcome {
    /// Its Thread finished and said what it did.
    Done,
    /// Its Thread could not go on and said why: what it needs is in the result.
    Blocked,
    /// Its Thread ended with an error, or was lost and not gone back to.
    Failed,
    /// A person stopped it and did not go on with it.
    Stopped,
    /// It was never started: it was taken back, or what it asked was refused for good.
    Withdrawn,
    /// A person stopped keeping track of it, after something was sent that could not be proven. Whatever was started is left as it is.
    Dropped,
}

impl Outcome {
    #[cfg(any(test, not(feature = "gui")))]
    pub fn words(self) -> &'static str {
        match self {
            Outcome::Done => "done",
            Outcome::Blocked => "blocked",
            Outcome::Failed => "failed",
            Outcome::Stopped => "stopped",
            Outcome::Withdrawn => "taken back before it started",
            Outcome::Dropped => "no longer followed",
        }
    }
}

/// Why a task is interrupted or not sure, where that is more than the place says.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Reason {
    /// The person stopped it.
    Stopped,
    /// Its session is gone: the Computer or the agent went away, or the session was closed.
    Gone,
    /// A start was sent and what became of it cannot be proven.
    StartUnproven,
    /// A stop was sent and what became of it cannot be proven.
    StopUnproven,
}

impl Reason {
    #[cfg(any(test, not(feature = "gui")))]
    pub fn words(self) -> &'static str {
        match self {
            Reason::Stopped => "it was stopped",
            Reason::Gone => "its Thread is gone",
            Reason::StartUnproven => "it was sent to start and it cannot be told whether it did",
            Reason::StopUnproven => "it was sent to stop and it cannot be told whether it did",
        }
    }
}
