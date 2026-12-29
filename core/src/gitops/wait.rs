//! Waiting for the checks of a pull request to end: `cursio git checks --wait`, and the tool `checks` of an agent that is
//! told to `wait`. A Manager that wants to know when the checks have ended otherwise asks again and again, and every ask
//! costs it a turn; here it asks once, and is answered when they have ended, or when one has failed (the ones that still
//! run are not waited for, b286: a Manager that is told of a failure reads it and mends it, and the others end the way they
//! end whether or not it waits), or when the pull request is closed or merged or there is none, or when the time it gave
//! is out.
//!
//! It asks `gh` as `pr_for_branch` does, and asks again while any check is pending and none has failed, at the pace that
//! the Board keeps for a pull request whose checks run (`watcher::interval`: one pace for both, none of its own).
//! `watcher::Watcher` itself is not used whole, for two reasons: it waits out a failure of an ask longer each time, where a
//! wait ends at the first one and never asks again; and it is about a window that may be hidden. (A pull request with a
//! failing check is not busy for either of them: the card is done with it, and so is the wait.) The time comes in as a
//! parameter (`Clock`), so that every rule here is tested without sleeping.

use super::{Check, CheckState, Checks, Error, Pr, PrState, Summary, pr_for_branch, watcher};
use serde::Serialize;
use std::path::Path;
use std::time::{Duration, Instant};

/// How long a wait is when `--timeout` did not say: two minutes, and the Manager asks again if it wants more.
pub const USUAL: Duration = Duration::from_secs(120);
/// The least and the most that `--timeout` is taken for, in seconds: a wait of less than a second is a plain ask, and a
/// wait of more than half an hour is a call that nobody is still holding.
pub const LEAST: f64 = 1.0;
pub const MOST: f64 = 1800.0;
/// How much longer than the time given a wait may last: the ask that is out where the time ends is given what `gh` is given to
/// say what a pull request is. The tool of an agent that waits is stopped after the time and this, and never before.
pub const OVER: Duration = super::gh::VIEW;

/// The time a wait is given, from what `--timeout` said: the usual one when nothing was said, else that many seconds, no
/// fewer than one and no more than 1800. What is not a number of seconds is refused, in the words of `cursio wait`.
pub fn timeout_of(said: Option<&str>) -> Result<Duration, String> {
    let Some(text) = said else { return Ok(USUAL) };
    let seconds = text.parse::<f64>().ok().filter(|seconds| seconds.is_finite() && *seconds >= 0.0);
    let seconds = seconds.ok_or_else(|| format!("--timeout wants a number, not {text}"))?;
    Ok(Duration::from_secs_f64(seconds.clamp(LEAST, MOST)))
}

/// How a wait ended.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Ended {
    /// No check is pending, and none failed.
    Passed,
    /// One failed or was cancelled. The wait ends at the first ask that sees one, and does not wait for the checks that are
    /// still pending (`Waited::early` says which they were); when none was pending it is the end of all of them, as it was.
    Failed,
    /// The pull request was closed, or merged.
    Closed,
    /// There was nothing to wait for: the branch has no pull request, or the pull request has no checks, or checks that
    /// GitHub did not word, which are no pass and no failure.
    #[serde(rename = "none")]
    Nothing,
    /// A check was still pending when the time was out.
    Timeout,
}

impl Ended {
    /// What `cursio git checks --wait` ends with, in the numbers of `cursio wait`: 0 when the checks passed, 3 when one
    /// failed, 4 when there was nothing to wait for (the pull request is closed or merged, or there is none or it has no
    /// checks), 124 when the time ran out. 1 and 2 stay what they are for every verb of `cursio git`: it went wrong, and
    /// it was not understood.
    pub fn code(self) -> i32 {
        match self {
            Ended::Passed => 0,
            Ended::Failed => crate::control::EXIT_EXITED,
            Ended::Closed | Ended::Nothing => crate::control::EXIT_STALLED,
            Ended::Timeout => crate::control::EXIT_TIMEOUT,
        }
    }
}

/// What a wait found, and how long it took.
#[derive(Clone, Debug, PartialEq)]
pub struct Waited {
    pub ended: Ended,
    /// Whole seconds from the first ask to the end.
    pub seconds: u64,
    /// The pull request as the last ask found it; none when the branch has none.
    pub pr: Option<Pr>,
}

impl Waited {
    /// The checks as the last ask found them; not known for a branch with no pull request, as `cursio git checks` says.
    pub fn checks(&self) -> Checks {
        self.pr.as_ref().map_or_else(Checks::unknown, |pr| pr.checks.clone())
    }

    /// What a wait that stopped at a failure left unwaited for: the check that failed first, the others that had failed by
    /// then, and the checks that were still running. None for every other end, and for a failure that was seen when the
    /// last of the checks had ended too, which is no early end and has the words it always had.
    pub fn early(&self) -> Option<Early> {
        if self.ended != Ended::Failed {
            return None;
        }
        let items = &self.pr.as_ref()?.checks.items;
        let mut failed = items.iter().filter(|check| is_bad(check)).map(|check| check.name.clone());
        let failed_first = failed.next()?;
        let still_running: Vec<String> = items.iter().filter(|check| check.state == CheckState::Pending).map(|check| check.name.clone()).collect();
        (!still_running.is_empty()).then(|| Early { failed_first, failed_with: failed.collect(), still_running })
    }
}

/// What a wait that ended on a failure did not wait for. The names are in the order that GitHub lists the checks: two that
/// failed between two asks are told in that order, which is not a clock; the wait ended at the first ask that saw either.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct Early {
    /// The check that failed (or was cancelled) first among those the last ask lists: the one that ended the wait.
    pub failed_first: String,
    /// The others that had failed by the same ask. Only the words tell it: `checks` says every state in the JSON.
    #[serde(skip)]
    pub failed_with: Vec<String>,
    /// The checks that had not ended, and were not waited for.
    pub still_running: Vec<String>,
}

/// Whether a check failed or was cancelled: what ends a wait before the others have.
fn is_bad(check: &Check) -> bool {
    matches!(check.state, CheckState::Failed | CheckState::Cancelled)
}

/// The time of a wait. The computer's own is `Real`; a test tells the time itself.
pub trait Clock {
    /// How long it has been since the wait began.
    fn elapsed(&mut self) -> Duration;
    /// Lets `how_long` go by.
    fn sleep(&mut self, how_long: Duration);
}

struct Real {
    began: Instant,
}

impl Clock for Real {
    fn elapsed(&mut self) -> Duration {
        self.began.elapsed()
    }

    fn sleep(&mut self, how_long: Duration) {
        std::thread::sleep(how_long);
    }
}

/// Whether what an ask found says the wait is over, and how: none while the pull request is open, no check has failed and
/// a check is pending.
fn settled(pr: &Pr) -> Option<Ended> {
    if pr.state != PrState::Open {
        return Some(Ended::Closed);
    }
    // A check that failed or was cancelled ends the wait at once, whatever else is still running (b286): what the Manager
    // does next is read the failure, and the others end the way they end whether or not it waits for them. The words and
    // `Waited::early` say that they were still running, so that nobody takes the end for theirs.
    if matches!(pr.checks.summary, Summary::Failing(_)) || pr.checks.items.iter().any(is_bad) {
        return Some(Ended::Failed);
    }
    // Nothing failed: the wait is over only when no check is pending.
    if pr.checks.is_pending() || pr.checks.items.iter().any(|check| check.state == CheckState::Pending) {
        return None;
    }
    Some(match pr.checks.summary {
        Summary::Passing => Ended::Passed,
        // Answered above; it is here so that the match is whole.
        Summary::Failing(_) => Ended::Failed,
        // A check that GitHub did not word is no pass. A pull request that GitHub lists no checks for yet (a push a moment
        // ago) has none to wait for: the words of the answer say so, and the Manager asks again if it expects some.
        // `Pending` is answered above; it is here so that the match is whole.
        Summary::None | Summary::Unknown | Summary::Pending(_) => Ended::Nothing,
    })
}

/// Asks, and asks again while any check is pending, until they have ended or one has failed, or the pull request is closed
/// or merged or there is none, or `timeout` is out. An ask that fails ends the wait at once with its error: a failure is never waited
/// out, so a `gh` that is not signed in is told in the first second and not after two minutes. The last ask is made where
/// the time ends, so that what is told is as new as the time asked for allows.
pub fn wait(
    timeout: Duration,
    ask: &mut dyn FnMut() -> Result<Option<Pr>, Error>,
    clock: &mut dyn Clock,
) -> Result<Waited, Error> {
    loop {
        let found = ask()?;
        let passed = clock.elapsed();
        let seconds = passed.as_secs();
        let ended = match &found {
            None => Some(Ended::Nothing),
            Some(pr) => settled(pr),
        };
        if let Some(ended) = ended {
            return Ok(Waited { ended, seconds, pr: found });
        }
        if passed >= timeout {
            return Ok(Waited { ended: Ended::Timeout, seconds, pr: found });
        }
        clock.sleep(watcher::interval(true, 0).min(timeout - passed));
    }
}

#[cfg(any(test, test_support))]
thread_local! {
    /// The clock that the next wait of a test of this thread keeps, in the place of the computer's: a test of checks that
    /// are never done tells the time itself, so that it does not sleep.
    static TOLD: std::cell::RefCell<Option<Box<dyn Clock>>> = const { std::cell::RefCell::new(None) };
}

/// Gives the next wait of this thread a clock that the test tells; what is left of it goes when the guard ends.
#[cfg(any(test, test_support))]
pub(super) fn tell_time(clock: impl Clock + 'static) -> TimeTold {
    TOLD.with(|slot| *slot.borrow_mut() = Some(Box::new(clock)));
    TimeTold
}

#[cfg(any(test, test_support))]
pub(super) struct TimeTold;

#[cfg(any(test, test_support))]
impl Drop for TimeTold {
    fn drop(&mut self) {
        TOLD.with(|slot| *slot.borrow_mut() = None);
    }
}

/// Waits for the checks of the pull request of the branch that `root` is on.
pub fn for_checks(root: &Path, timeout: Duration) -> Result<Waited, Error> {
    let mut ask = || pr_for_branch(root);
    #[cfg(any(test, test_support))]
    if let Some(mut clock) = TOLD.with(|slot| slot.borrow_mut().take()) {
        return wait(timeout, &mut ask, clock.as_mut());
    }
    wait(timeout, &mut ask, &mut Real { began: Instant::now() })
}
