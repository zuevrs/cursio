//! How a Thread is coming up, worked out once. The room of a Thread (its wait, its failure, its band) and its field (in the middle of the pane or at the foot, with the
//! animation behind the room or without) depend on the same few facts: whether the agent is on its way, whether a session of an earlier time is asked for, whether the
//! program is over. Each reader used to work them out for itself, from the log and from what the pane knows before the program has said a word: five booleans handed to
//! three functions (`field_wants_middle`, `room_is_alive`, `pill_says_start`) and three overrides of `state_of` in the window's `States`, which had to agree, and were mended
//! one fault at a time. `Start::of` reads them in one place, from the log (what the events of the program have folded into, `ChatLog::apply`) and from the few facts of the
//! pane that the log does not carry (`StartFacts`), and the room and the field read the one value. No window is named here, so the order of a start is tested with plain events.

use super::ended::{Ended, Why};
use super::{State, awaits_the_look, field_wants_middle, is_fresh, room_is_alive, starts_empty, starts_quietly, state_of, wakes_over_its_rows};
use crate::chat::ChatLog;

/// What the window knows of a pane that the log of its Thread does not carry.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct StartFacts {
    /// Whether the session has something in it, as its file says, where that could be looked at (`state_of`).
    pub content: Option<bool>,
    /// Whether the files of the agent are being looked into to find that out (`awaits_the_look`).
    pub looking: bool,
    /// Whether the pane was switched to a Thread that begins anew, for want of a session to go back to.
    pub began_anew: bool,
    /// Whether the pane was told that it goes back to a session, or its line says `--resume` and the program has not yet said a word: the session is asked for before the program
    /// says which.
    pub asks_for_a_session: bool,
    /// Whether the Thread was asked to go back to a session and is in it still (its agent has named no other).
    pub went_back: bool,
    /// How the program ended, when it has.
    pub ended: Option<Ended>,
}

/// Where a Thread is on its way from the press to its first answer, in the order that it goes: the agent is on its way (`Opening`), a session of an earlier time is asked
/// for or looked into (`Loading`), the Thread is up (`Ready`), or it ended: it could not come up with the session that was asked for (`Failed`) or its program is gone (`Ended`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum StartPhase {
    Opening,
    Loading,
    Ready,
    Failed,
    Ended,
}

/// The one value that the room and the field of a Thread read.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Start {
    pub phase: StartPhase,
    /// What the room is laid over with: a wait, a failure, a band, or nothing (`State`).
    pub state: State,
    /// Whether something is drawn in the place of the greeting: a state, or the empty room that offers a start.
    pub covers: bool,
    /// Whether the room has nothing in it yet and nothing else is told of it (`is_fresh`).
    pub fresh: bool,
    /// Whether that empty room is the plain one: no state, and the Thread did not begin anew.
    pub plain_fresh: bool,
    /// Whether the field stands in the middle of the pane (`field_wants_middle`).
    pub field_in_middle: bool,
    /// Whether the room has its animation, the field of glyphs behind it (`room_is_alive`).
    pub room_is_alive: bool,
}

impl Start {
    /// How the Thread of `log` is coming up, from what the program told and what the pane knows. `log` is `None` for a pane that has no Thread.
    pub fn of(log: Option<&ChatLog>, facts: &StartFacts) -> Start {
        let state = state_in_room(log, facts);
        let fresh = log.is_some_and(|log| is_fresh(log, &state));
        let plain_fresh = fresh && matches!(state, State::Plain);
        let covers = fresh || !matches!(state, State::Plain | State::Anew | State::Ended(Ended { why: Why::Stopped | Why::TimedOut | Why::NotReady(_) | Why::Refused | Why::NotStarted, .. }));
        let field_in_middle = field_wants_middle(plain_fresh, log.is_some_and(starts_quietly), covers, facts.began_anew, facts.went_back);
        let alive = room_is_alive(plain_fresh, log.is_some_and(starts_empty), covers, facts.began_anew);
        let phase = match &state {
            State::Failed { .. } => StartPhase::Failed,
            State::Ended(_) => StartPhase::Ended,
            State::Loading { .. } => StartPhase::Loading,
            _ if log.is_some_and(|log| !log.ready && !log.over) => StartPhase::Opening,
            _ => StartPhase::Ready,
        };
        Start { phase, state, covers, fresh, plain_fresh, field_in_middle, room_is_alive: alive }
    }

    /// Whether what is drawn is all that is shown, the list of messages not being: while the session is asked for or looked into (`Loading`), when it could not be had
    /// (`Failed`), and when its program is not installed.
    pub fn hides_the_list(&self) -> bool {
        matches!(self.phase, StartPhase::Loading | StartPhase::Failed) || matches!(self.state, State::Ended(Ended { why: Why::NotInstalled, .. }))
    }
}

/// What the room of the Thread is laid over with: what `state_of` says of the log, and the three things that only the pane knows before the program has said so.
fn state_in_room(log: Option<&ChatLog>, facts: &StartFacts) -> State {
    let state = log.map_or(State::Plain, |log| match state_of(log, facts.content, facts.began_anew) {
        // A pane that was started to go back to a session (`Terminal::resumed_from`) knows it before the program has said which: until the program is up (or over) the Thread waits
        // for it, as it does once the first thing the program says carries the session (`state_of`). So the room is the wait, and the field is not in the middle for the moments
        // before that. So does a Thread that is shown before its program has said a word and whose line says `--resume` (`Terminal::waits_for_a_session_unheard`).
        State::Plain if !log.ready && !log.over && !log.login && facts.asks_for_a_session && !log.previewing() && !wakes_over_its_rows(log) => State::Loading { waiting: None },
        // The agent loaded the session and told nothing, and its files are being looked into: which room this is, the plain one or the one that says what the agent keeps, is not
        // known until they answer, so the wait goes on. The field stays at the foot where it stood in it, and the answer keeps it there (the plain room of a Thread that went back
        // to a session has its field at the foot, `field_wants_middle`), not up to the middle for the moments of the lookup and down after them.
        State::Plain if facts.looking && awaits_the_look(log) => State::Loading { waiting: None },
        state => state,
    });
    // A conversation that is over and was up is plainly the conversation, with a band in the place of the field; one that could not come up or whose program is not installed has its
    // own card in the room.
    match (state, facts.ended.clone()) {
        (_, Some(ended)) if ended.why == Why::NotInstalled => State::Ended(ended),
        (State::Plain, Some(ended)) => State::Ended(ended),
        (state, _) => state,
    }
}

#[cfg(test)]
#[path = "start_tests.rs"]
mod tests;
