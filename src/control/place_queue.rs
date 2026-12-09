//! A start that the helpers at work refused waits for a place. The cap on helpers (`orchestration.max_children`) counts the ones at work, and a helper at work ends, so a start that
//! finds every place taken has only to wait; the Manager that asked need not look at `cursio whoami` and ask again, which costs it a turn each time. The command line does the
//! waiting: it looks again every two seconds, says once that it waits and again each minute, and starts the helper itself when a place is free (`wait_in_turn`).
//!
//! What no wait mends is not waited for: orchestration switched off, a family that is too deep, and finished helpers that fill the second ceiling are given back as they are
//! (`server::waits_for_a_place` tells the one refusal from the others). After `PATIENCE` the refusal is given back too, with how long it waited, so that a Manager is never held for
//! ever, and a call that an agent's tool made is held to `TOOL_PATIENCE`: the tool ends its command after half a minute, and an end that is cut would hide the refusal under a timeout.
//! The starts of one Manager that wait together go in the order they asked (`place_line`): a start tries only when it is the first of the line, so that a place that a helper's end
//! frees is taken by the start that asked first and not by whichever happens to look at that moment.

use super::place_line::Order;
use std::time::Duration;

/// How long a start that a person or an agent's own shell made waits for a place before it gives the refusal back.
pub(super) const PATIENCE: Duration = Duration::from_secs(20 * 60);

/// How long a start made for one of an agent's tools waits: the tool ends its command at 30 seconds at the least, and the start still has its own work to do once it has its place.
pub(super) const TOOL_PATIENCE: Duration = Duration::from_secs(10);

/// How long between two looks at the places.
pub(super) const LOOK_EVERY: Duration = Duration::from_secs(2);

/// How often a start that waits says that it still does.
const SAY_EVERY: Duration = Duration::from_secs(60);

/// How long a start waits for a place, as the command that makes it is called: a call of an agent's tool (`CALLER_VARIABLE` says so) is held to `TOOL_PATIENCE`.
pub(super) fn patience() -> Duration {
    patience_of(std::env::var(super::CALLER_VARIABLE).is_ok_and(|value| value == super::CALLER_IS_AGENT))
}

/// `patience` for a call that an agent's tool made (`by_tool`) or does not.
pub(super) fn patience_of(by_tool: bool) -> Duration {
    if by_tool { TOOL_PATIENCE } else { PATIENCE }
}

/// Runs `attempt` when it is this start's turn (`order`) and, as long as the helpers at work refuse it for want of a place, again after a pause of `LOOK_EVERY`, until it is not
/// refused so or `patience` has passed. A start that has others before it in the line does not try: it only waits for its turn, and the time it waits for it counts as the time it
/// waits for a place. What `attempt` says in any other case is given back at once, a start that was made and one that no wait would mend alike; the turn is not given up here, for
/// the caller may have more to make before the start is made (`place_line`). `pause` is the wait itself and `say` tells the person or the agent what is going on; both are given so
/// that a test needs no clock.
pub(super) fn wait_in_turn<T>(
    order: &mut dyn Order,
    patience: Duration,
    mut attempt: impl FnMut() -> Result<T, String>,
    mut pause: impl FnMut(Duration),
    mut say: impl FnMut(&str),
) -> Result<T, String> {
    let mut waited = Duration::ZERO;
    let mut said_at: Option<Duration> = None;
    let mut refusal: Option<String> = None;
    loop {
        if order.may_go() {
            match attempt() {
                Err(message) if crate::server::waits_for_a_place(&message) => {
                    order.refused();
                    refusal = Some(message);
                }
                done => return done,
            }
        }
        if waited >= patience {
            return Err(gave_up(refusal.as_deref(), waited, order.ahead()));
        }
        if said_at.is_none_or(|at| waited >= at + SAY_EVERY) {
            say(&waiting_words(refusal.as_deref(), waited, patience, order.ahead()));
            said_at = Some(waited);
        }
        pause(LOOK_EVERY);
        waited += LOOK_EVERY;
    }
}

/// What a start says as it waits: the first time, that every place is taken and that the start goes by itself (and how many starts asked before it, where some did); later, that it
/// still waits and for how long. `refusal` is the server's last refusal of this start, none for one that has not been let to try yet.
fn waiting_words(refusal: Option<&str>, waited: Duration, patience: Duration, ahead: usize) -> String {
    told_words(refusal.map(taken_words), waited, patience, ahead)
}

/// What a start says of itself when the server that holds it tells where it stands (`Reply::Queued`, `server_place`): the same words as a start that the command line holds itself says
/// (`waiting_words`), from the number of helpers at work and of starts before it that the server gave, none at work where the start was not refused yet. `waited` is zero for the first news.
pub(super) fn queued_words(working: u32, ahead: u32, waited: Duration, patience: Duration) -> String {
    let taken = (working > 0).then(|| taken_count_words(Some(working)));
    told_words(taken, waited, patience, ahead as usize)
}

/// `waiting_words` from the words that say what stands in the start's way (`taken_words`), none for a start that was not let to try yet.
fn told_words(taken: Option<String>, waited: Duration, patience: Duration, ahead: usize) -> String {
    if !waited.is_zero() {
        return match ahead {
            0 => format!("still waiting for a place ({})", span(waited)),
            ahead => format!("still waiting for its turn and a place ({}; {} before it)", span(waited), starts(ahead)),
        };
    }
    let end = "Ctrl-C ends the wait; to go on meanwhile, run the command in the background";
    match (taken, ahead) {
        (Some(taken), 0) => format!("{taken}; this start waits up to {} for one to finish and then goes by itself ({end})", span(patience)),
        (Some(taken), ahead) => format!(
            "{taken}; {} asked before this one and go first; this start waits up to {} for its turn and then goes by itself ({end})",
            starts(ahead),
            span(patience)
        ),
        (None, ahead) => format!("{} for a place asked before this one; this start goes in its turn and waits up to {} for it ({end})", starts(ahead.max(1)), span(patience)),
    }
}

/// How many helpers stand in the way, as the server's refusal says it.
fn taken_words(refusal: &str) -> String {
    taken_count_words(crate::server::refusal_count(refusal))
}

/// `taken_words` from the number that the refusal named, where it named one.
fn taken_count_words(count: Option<u32>) -> String {
    match count {
        Some(1) => "1 helper is at work and every place for helpers is taken".to_string(),
        Some(count) => format!("{count} helpers are at work and every place for helpers is taken"),
        None => "every place for helpers is taken by helpers at work".to_string(),
    }
}

/// The refusal as it is given back when no place came free: the server's own words, and how long the start waited (and for its turn, where starts that asked first stood before it).
/// A start that was never let to try has no words of the server's to give, and says what it waited for.
fn gave_up(refusal: Option<&str>, waited: Duration, ahead: usize) -> String {
    match (refusal, ahead) {
        (Some(refusal), 0) => format!("{refusal}; it waited {} for a place and none came free", span(waited)),
        (Some(refusal), ahead) => format!("{refusal}; it waited {} for its turn and a place, with {} before it, and none came free", span(waited), starts(ahead)),
        (None, ahead) => format!("refused: this start waited {} for its turn, with {} that asked before it still waiting for a place, and none came", span(waited), starts(ahead.max(1))),
    }
}

/// A number of starts, as a person says it.
fn starts(count: usize) -> String {
    if count == 1 { "1 start".to_string() } else { format!("{count} starts") }
}

/// A time in the words a person says it: whole minutes where it is a whole number of them, else seconds.
fn span(time: Duration) -> String {
    let seconds = time.as_secs();
    match (seconds / 60, seconds % 60) {
        (1, 0) => "1 minute".to_string(),
        (minutes, 0) if minutes > 1 => format!("{minutes} minutes"),
        _ => format!("{seconds} seconds"),
    }
}
