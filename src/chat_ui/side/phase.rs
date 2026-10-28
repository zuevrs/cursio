//! What a side is at, as one value, and the one function that moves it. The window reads the side's program (what its chat log says) into a `Seen`
//! and `step` says the phase after it; nothing in here touches a pane, so each way a side goes is a test of data.
//!
//! The phases: `Closed` (no side; nothing runs), `Starting` (the program is asked for and has not said it is up), `Ready` (it is up in the fork, held
//! to the mode that only reads: the engine says nothing to the agent before the agent has taken that, `acp::Options::side`), `Asking` (a question
//! has gone to it and the answer is on its way) and `Failed(why)`. A side that failed is never touched again, and never touches the Thread it was
//! asked beside: its card shows the reason, and closing the card ends the program.

use crate::chat::{ChatLog, Input, Item};
use std::time::Duration;

/// How long a side may take to be up before it is said to have failed: a fork copies a session, and an agent that has to start its program
/// first (`npx` fetching an adapter) takes its time, so this is long, and short of the half minute at which the engine gives up on a mode.
pub(crate) const STARTS_WITHIN: Duration = Duration::from_secs(60);

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum Phase {
    Closed,
    Starting,
    Ready,
    Asking,
    /// It cannot be asked: why, in words for a person (lower case, no full stop).
    Failed(String),
}

impl Phase {
    /// Whether the field takes what is typed: the side is up, whether or not an answer is on its way (a second question waits for its turn).
    pub(crate) fn takes_questions(&self) -> bool {
        matches!(self, Phase::Ready | Phase::Asking)
    }

    /// Whether the side's program is, or may still be, running: a card that is closed ends it in each of these.
    pub(crate) fn runs(&self) -> bool {
        !matches!(self, Phase::Closed)
    }

    /// The word a script reads (`describe`, the probe names of the card).
    pub(crate) fn word(&self) -> &'static str {
        match self {
            Phase::Closed => "closed",
            Phase::Starting => "starting",
            Phase::Ready => "ready",
            Phase::Asking => "asking",
            Phase::Failed(_) => "failed",
        }
    }
}

/// What the window sees of the side's program at one moment.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) struct Seen {
    /// The program has told a chat (it is `cursio acp` and it started).
    pub heard: bool,
    pub ready: bool,
    /// The chat ended: it failed, or the program did.
    pub over: bool,
    /// An answer is being written, or a question of the agent's waits.
    pub busy: bool,
    /// The last thing the chat said that went wrong (a note that is bad), which is the reason when it ended.
    pub reason: Option<String>,
    /// How long the side has been starting.
    pub waited: Duration,
}

impl Seen {
    /// What a log says, with how long the side has been going.
    pub(crate) fn of(log: Option<&ChatLog>, waited: Duration) -> Seen {
        let Some(log) = log else {
            return Seen { waited, ..Seen::default() };
        };
        let reason = log.items.iter().rev().find_map(|item| match item {
            Item::Note { text, bad: true } => Some(text.clone()),
            _ => None,
        });
        Seen { heard: true, ready: log.ready, over: log.over, busy: log.working.is_some() || log.asked().is_some(), reason, waited }
    }
}

/// The phase after what is seen. A side that failed, or was closed, stays so; one that is starting is up when its chat says so, or has failed when it
/// ended or took too long; one that is up is asking while an answer is on its way, and ready again when it is not.
pub(crate) fn step(now: &Phase, seen: &Seen) -> Phase {
    match now {
        Phase::Closed => Phase::Closed,
        Phase::Failed(why) => Phase::Failed(why.clone()),
        Phase::Starting | Phase::Ready | Phase::Asking => {
            if seen.over {
                return Phase::Failed(seen.reason.clone().unwrap_or_else(|| "it ended before it could be asked".to_string()));
            }
            if *now == Phase::Starting {
                if !seen.ready {
                    return if seen.waited >= STARTS_WITHIN {
                        Phase::Failed(seen.reason.clone().unwrap_or_else(|| "it did not open within a minute".to_string()))
                    } else {
                        Phase::Starting
                    };
                }
                return if seen.busy { Phase::Asking } else { Phase::Ready };
            }
            if seen.busy { Phase::Asking } else { Phase::Ready }
        }
    }
}

/// What the side says to a question that its agent asks of the person: no, always. A permission to edit, to run a command or to answer a form is
/// not the side's to give, and an agent that is held to reading by a mode that still asks (Codex's `read-only`) is kept so by this. None where
/// nothing is asked.
pub(crate) fn refusal(log: &ChatLog) -> Option<Input> {
    log.asked().map(|ask| Input::Answer { ask: ask.id, choice: None })
}

/// A reason as a sentence for the card to say: the first letter a capital and a full stop at the end, whichever way it was worded (the engine's
/// are sentences already, the phase's own are not).
pub(crate) fn sentence(why: &str) -> String {
    let why = why.trim();
    let mut chars = why.chars();
    let Some(first) = chars.next() else { return String::new() };
    let mut words: String = first.to_uppercase().chain(chars).collect();
    if !words.ends_with(['.', '!', '?']) {
        words.push('.');
    }
    words
}
