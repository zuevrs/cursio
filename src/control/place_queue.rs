//! A start that the helpers at work refused waits for a place. The cap on helpers (`orchestration.max_children`) counts the ones at work, and a helper at work ends, so a start that
//! finds every place taken has only to wait; the Manager that asked need not look at `cursio whoami` and ask again, which costs it a turn each time. The command line does the
//! waiting: it looks again every two seconds, says once that it waits and again each minute, and starts the helper itself when a place is free (`wait_for_a_place`).
//!
//! What no wait mends is not waited for: orchestration switched off, a family that is too deep, and finished helpers that fill the second ceiling are given back as they are
//! (`server::waits_for_a_place` tells the one refusal from the others). After `PATIENCE` the refusal is given back too, with how long it waited, so that a Manager is never held for
//! ever, and a call that an agent's tool made is held to `TOOL_PATIENCE`: the tool ends its command after half a minute, and an end that is cut would hide the refusal under a timeout.
//! No order is kept among starts that wait together: whichever finds the place first takes it.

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

/// Runs `attempt` and, as long as the helpers at work refuse it for want of a place, again after a pause of `LOOK_EVERY`, until it is not refused so or `patience` has passed. What
/// `attempt` says in any other case is given back at once, a start that was made and one that no wait would mend alike. `pause` is the wait itself and `say` tells the person or the
/// agent what is going on; both are given so that a test needs no clock.
pub(super) fn wait_for_a_place<T>(
    patience: Duration,
    mut attempt: impl FnMut() -> Result<T, String>,
    mut pause: impl FnMut(Duration),
    mut say: impl FnMut(&str),
) -> Result<T, String> {
    let mut waited = Duration::ZERO;
    let mut said_at: Option<Duration> = None;
    loop {
        let refusal = match attempt() {
            Err(message) if crate::server::waits_for_a_place(&message) => message,
            done => return done,
        };
        if waited >= patience {
            return Err(gave_up(&refusal, waited));
        }
        if said_at.is_none_or(|at| waited >= at + SAY_EVERY) {
            say(&waiting_words(&refusal, waited, patience));
            said_at = Some(waited);
        }
        pause(LOOK_EVERY);
        waited += LOOK_EVERY;
    }
}

/// What a start says as it waits: the first time, that every place is taken and that the start goes by itself; later, that it still waits and for how long.
fn waiting_words(refusal: &str, waited: Duration, patience: Duration) -> String {
    if waited.is_zero() {
        let taken = match crate::server::refusal_count(refusal) {
            Some(1) => "1 helper is at work and every place for helpers is taken".to_string(),
            Some(count) => format!("{count} helpers are at work and every place for helpers is taken"),
            None => "every place for helpers is taken by helpers at work".to_string(),
        };
        format!(
            "{taken}; this start waits up to {} for one to finish and then goes by itself (Ctrl-C ends the wait; to go on meanwhile, run the command in the background)",
            span(patience)
        )
    } else {
        format!("still waiting for a place ({})", span(waited))
    }
}

/// The refusal as it is given back when no place came free: the server's own words, and how long the start waited.
fn gave_up(refusal: &str, waited: Duration) -> String {
    format!("{refusal}; it waited {} for a place and none came free", span(waited))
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
