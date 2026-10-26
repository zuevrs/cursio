//! Waiting for the checks of a pull request to end: `cursio git checks --wait`, and the tool `checks` of an agent that is
//! told to `wait`. A Manager that wants to know when the checks have ended otherwise asks again and again, and every ask
//! costs it a turn; here it asks once, and is answered when they have ended, or when the pull request is closed or merged
//! or there is none, or when the time it gave is out.
//!
//! It asks `gh` as `pr_for_branch` does, and asks again while any check is pending, at the pace that the Board keeps for
//! a pull request whose checks run (`watcher::interval`: one pace for both, none of its own). `watcher::Watcher` itself is
//! not used whole, for three reasons: it waits out a failure longer each time, where a wait ends at the first one and
//! never asks again; it takes a pull request with a failing check for one that is not busy (the card is done with it),
//! where a wait goes on until no check is pending; and it is about a window that may be hidden. The time comes in as a
//! parameter (`Clock`), so that every rule here is tested without sleeping.

use super::{CheckState, Checks, Error, Pr, PrState, Summary, pr_for_branch, watcher};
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
    /// No check is pending, and one failed or was cancelled.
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

/// Whether what an ask found says the wait is over, and how: none while the pull request is open and a check is pending.
fn settled(pr: &Pr) -> Option<Ended> {
    if pr.state != PrState::Open {
        return Some(Ended::Closed);
    }
    // The summary lets a failure outrank a check that is not done; a wait is over only when no check is.
    if pr.checks.is_pending() || pr.checks.items.iter().any(|check| check.state == CheckState::Pending) {
        return None;
    }
    Some(match pr.checks.summary {
        Summary::Passing => Ended::Passed,
        Summary::Failing(_) => Ended::Failed,
        // A check that GitHub did not word is no pass. A pull request that GitHub lists no checks for yet (a push a moment
        // ago) has none to wait for: the words of the answer say so, and the Manager asks again if it expects some.
        // `Pending` is answered above; it is here so that the match is whole.
        Summary::None | Summary::Unknown | Summary::Pending(_) => Ended::Nothing,
    })
}

/// Asks, and asks again while any check is pending, until they have ended, or the pull request is closed or merged or
/// there is none, or `timeout` is out. An ask that fails ends the wait at once with its error: a failure is never waited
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

#[cfg(test)]
thread_local! {
    /// The clock that the next wait of a test of this thread keeps, in the place of the computer's: a test of checks that
    /// are never done tells the time itself, so that it does not sleep.
    static TOLD: std::cell::RefCell<Option<Box<dyn Clock>>> = const { std::cell::RefCell::new(None) };
}

/// Gives the next wait of this thread a clock that the test tells; what is left of it goes when the guard ends.
#[cfg(test)]
pub(super) fn tell_time(clock: impl Clock + 'static) -> TimeTold {
    TOLD.with(|slot| *slot.borrow_mut() = Some(Box::new(clock)));
    TimeTold
}

#[cfg(test)]
pub(super) struct TimeTold;

#[cfg(test)]
impl Drop for TimeTold {
    fn drop(&mut self) {
        TOLD.with(|slot| *slot.borrow_mut() = None);
    }
}

/// Waits for the checks of the pull request of the branch that `root` is on.
pub fn for_checks(root: &Path, timeout: Duration) -> Result<Waited, Error> {
    let mut ask = || pr_for_branch(root);
    #[cfg(test)]
    if let Some(mut clock) = TOLD.with(|slot| slot.borrow_mut().take()) {
        return wait(timeout, &mut ask, clock.as_mut());
    }
    wait(timeout, &mut ask, &mut Real { began: Instant::now() })
}
