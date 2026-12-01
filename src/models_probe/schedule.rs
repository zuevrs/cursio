//! WHEN the reads of the agents' models start (the owner's A1196: a tab that began to read only when it was lit showed `No list` for agents that could have been asked a minute earlier).
//! A pure function of what the window knows and of how long things have been: it names the one read that may start now, or how long to wait before it looks again. The window's own clock
//! and the store of reads (`models_probe`) are on the other side of it, so the order, the gaps and the retry are tested with a clock that is made up.
//!
//! The rules, in the owner's terms: soon after the window's first paint and not before (`HEAD_START`); ONE read at a time, with a gap after one ends before the next starts (`GAP`); never while
//! a Thread is streaming (the window has enough to do; looked at again in `RECHECK`); the agents that were never asked go first, in the order the window lists them; a read that failed is asked
//! ONCE more after a pause (`RETRY_PAUSE`) and, having failed twice, not again by itself (`MOST_TRIES`): the tab says why and has `Try again`, which asks at once and is no part of this.

use std::time::Duration;

/// How long after the window's first paint the first read may start: the first moments of a window have enough to do.
pub(crate) const HEAD_START: Duration = Duration::from_secs(4);
/// How long after one read ends the next may start: one at a time, with a breath between.
pub(crate) const GAP: Duration = Duration::from_secs(5);
/// How long after a read failed it is asked once more: a program that was not there yet, or a connection that was not up, may be by then.
pub(crate) const RETRY_PAUSE: Duration = Duration::from_secs(30);
/// How long to wait before looking again where something is in the way now: a read that goes on, a Thread that streams.
pub(crate) const RECHECK: Duration = Duration::from_secs(3);
/// How long to wait before looking again where there is nothing to read: an agent may become ready.
pub(crate) const IDLE_RECHECK: Duration = Duration::from_secs(60);
/// The most times that the window asks for the models of an agent by itself: the first and one more. More are a person's (`Try again`).
pub(crate) const MOST_TRIES: u8 = 2;

/// What the store knows of the read of one agent, for the timetable.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum State {
    /// Never asked in this run, and a read may be asked (the card has a way, and the list is missing or old).
    Unasked,
    /// Going on now.
    Reading,
    /// Nothing to ask: a list is known, the card has no way, the read is the kind that is a person's to light (`ModelList::OneShotOnce`), or it failed `MOST_TRIES` times.
    Settled,
    /// Failed `tries` times (less than `MOST_TRIES`), `ago` ago.
    Failed { tries: u8, ago: Duration },
}

/// An agent that the window has a tab for, in the order that the window lists them.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Candidate {
    pub(crate) key: &'static str,
    pub(crate) state: State,
}

/// What the window knows of the moment.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Moment {
    /// How long since the window's first paint.
    pub(crate) since_paint: Duration,
    /// How long since the last read of any agent ended, where one has.
    pub(crate) since_last_end: Option<Duration>,
    /// A Thread of the window is streaming.
    pub(crate) busy: bool,
}

/// What to do now.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Next {
    /// Start the read of this agent.
    Start(&'static str),
    /// Nothing may start yet: look again after this long.
    Wait(Duration),
    /// There is nothing to read: look again after `IDLE_RECHECK`.
    Idle,
}

/// The read that may start now, or how long until the window looks again.
pub(crate) fn next(moment: &Moment, agents: &[Candidate]) -> Next {
    // One at a time: a read that goes on holds the rest back.
    if agents.iter().any(|agent| agent.state == State::Reading) {
        return Next::Wait(RECHECK);
    }
    // The agents never asked go first, in the window's order; then the one whose pause ends first.
    let first = agents.iter().find(|agent| agent.state == State::Unasked).map(|agent| (agent.key, Duration::ZERO));
    let retry = || {
        agents
            .iter()
            .filter_map(|agent| match agent.state {
                State::Failed { tries, ago } if tries < MOST_TRIES => Some((agent.key, RETRY_PAUSE.saturating_sub(ago))),
                _ => None,
            })
            .min_by_key(|(_, left)| *left)
    };
    let Some((key, pause_left)) = first.or_else(retry) else { return Next::Idle };
    let head_left = HEAD_START.saturating_sub(moment.since_paint);
    let gap_left = moment.since_last_end.map_or(Duration::ZERO, |since| GAP.saturating_sub(since));
    let wait = head_left.max(gap_left).max(pause_left);
    match (wait.is_zero(), moment.busy) {
        (true, false) => Next::Start(key),
        (true, true) => Next::Wait(RECHECK),
        (false, _) => Next::Wait(wait),
    }
}
