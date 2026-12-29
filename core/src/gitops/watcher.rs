//! When to ask GitHub about the pull request of a branch again, so that the card can keep its checks fresh without
//! hammering `gh` (which is a request over a network, and has a rate limit that is the person's own).
//!
//! It is a function of the time and of what the last asks found, and it runs nothing: the window asks it `next_in`
//! to set its timer, asks `gh` when `due`, and tells it what came back with `record`. Time comes in as a parameter, so
//! that every rule here is tested without waiting.
//!
//! The rules: while a pull request is open and its checks are not done, every 15 seconds at most; otherwise every 2
//! minutes; after a failure, longer each time it fails again (up to half an hour), and at once for a failure that
//! will not mend by itself (no `gh`, no sign-in, no GitHub remote); never while the window is hidden; and never two
//! asks less than 15 seconds apart, however often the person asks for one. A branch that only a row of the list of tabs
//! wants (`set_background`: nobody is looking at it) keeps the 2 minutes while its checks run too.

use super::{Error, Pr, PrState};
use std::time::{Duration, Instant};

/// How soon again while the checks of an open pull request are running, and the least between any two asks.
pub const BUSY: Duration = Duration::from_secs(15);
/// How soon again when nothing is running.
pub const QUIET: Duration = Duration::from_secs(120);
/// The longest wait that failures bring it to.
pub const LONGEST: Duration = Duration::from_secs(30 * 60);
/// How long an ask that has not come back is waited for before another is allowed: longer than `gh` is given.
const STUCK: Duration = Duration::from_secs(180);

/// How long to wait after an ask that found the checks running (`busy`) or not, and `failures` asks in a row that
/// failed since one did not.
pub fn interval(busy: bool, failures: u32) -> Duration {
    let base = if busy { BUSY } else { QUIET };
    base.saturating_mul(1u32 << failures.min(16)).min(LONGEST)
}

/// Whether an ask that came back says the checks are running: the pull request is open, and some are not done.
fn busy_in(result: &Result<Option<Pr>, Error>) -> bool {
    matches!(result, Ok(Some(pr)) if pr.state == PrState::Open && pr.checks.is_pending())
}

/// A failure that waiting does not mend: a person has to install or sign in, or the folder is not what it was thought.
fn lasting(error: &Error) -> bool {
    matches!(error, Error::GhMissing | Error::GhNotSignedIn | Error::NoGithubRemote | Error::NotARepo | Error::NoGit)
}

#[derive(Clone, Debug)]
pub struct Watcher {
    visible: bool,
    /// When the last ask came back.
    asked: Option<Instant>,
    /// An ask has gone out, and when.
    in_flight: Option<Instant>,
    /// What the last ask that worked found.
    busy: bool,
    /// How many asks in a row have failed.
    failures: u32,
    /// The person wants it looked at now.
    nudged: bool,
    /// Nobody is looking at the branch: it is asked about only for a row of the list of tabs that says its pull request. It is asked on the
    /// quiet pace whatever its checks are doing, so that the folders of a long list do not each ask every 15 seconds.
    background: bool,
}

impl Default for Watcher {
    fn default() -> Watcher {
        Watcher::new()
    }
}

impl Watcher {
    /// A window that is shown, and has not asked yet.
    pub fn new() -> Watcher {
        Watcher { visible: true, asked: None, in_flight: None, busy: false, failures: 0, nudged: false, background: false }
    }

    /// The window is shown, or hidden (minimised, or another desktop): nothing is asked while it is hidden.
    pub fn set_visible(&mut self, visible: bool) {
        self.visible = visible;
    }

    /// The branch is looked at by nobody (it is in a tab that is not in front), or it is again: a look at one that is not is never sooner than
    /// the quiet pace, so a branch whose checks run is asked about every 2 minutes and not every 15 seconds until its tab is in front.
    pub fn set_background(&mut self, background: bool) {
        self.background = background;
    }

    /// Whether nobody looks at the branch (`set_background`).
    pub fn is_background(&self) -> bool {
        self.background
    }

    /// The person did something that changes the answer (pushed, made a pull request) or asked to look again: ask as
    /// soon as the least wait between two asks allows.
    pub fn nudge(&mut self) {
        self.nudged = true;
    }

    /// What the ask is about changed under it (a person picked another base to compare the branch with): the next ask is at once, and not only when the least wait between two
    /// asks is over. An ask that is out is still waited for, unless the window gives it up first (`give_up`).
    pub fn again(&mut self) {
        self.asked = None;
    }

    /// How long until the next ask is due; zero when it is. None while the window is hidden: not at all.
    pub fn next_in(&self, now: Instant) -> Option<Duration> {
        if !self.visible {
            return None;
        }
        let since = |then: Instant| now.saturating_duration_since(then);
        if let Some(sent) = self.in_flight {
            // Not another while one is out, unless it is lost.
            return Some(STUCK.saturating_sub(since(sent)));
        }
        let Some(asked) = self.asked else { return Some(Duration::ZERO) };
        let wait = if self.nudged { BUSY } else { interval(self.busy && !self.background, self.failures) };
        Some(wait.saturating_sub(since(asked)))
    }

    /// An ask is to be made now.
    pub fn due(&self, now: Instant) -> bool {
        self.next_in(now) == Some(Duration::ZERO)
    }

    /// The ask is made: no other is due until it has come back (or has been lost for too long).
    pub fn begin(&mut self, now: Instant) {
        self.in_flight = Some(now);
    }

    /// The ask that is out is given up: it was sent before something changed under it (a merge, a new pull request), so what it brings back
    /// is not wanted, and it is not waited for either (a lost ask holds the next one back for `STUCK`). The next is due as the rules say from
    /// the last ask that did come back, and at once when it is nudged. Only the window's own events call this: a person's Refresh must not,
    /// or a hand that clicks again and again would cancel every ask that was about to answer.
    pub fn give_up(&mut self) {
        self.in_flight = None;
    }

    /// What the ask found, when it came back.
    pub fn record(&mut self, now: Instant, result: &Result<Option<Pr>, Error>) {
        self.in_flight = None;
        self.asked = Some(now);
        self.nudged = false;
        match result {
            Ok(_) => {
                self.failures = 0;
                self.busy = busy_in(result);
            }
            // A failure that will not mend by itself is waited out at the longest, and not tried over and over.
            Err(error) if lasting(error) => self.failures = 16,
            Err(_) => self.failures = self.failures.saturating_add(1).min(16),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::super::{Check, CheckState, Checks, Mergeable};
    use super::*;

    fn pr(state: PrState, checks: &[CheckState]) -> Pr {
        let items = checks.iter().map(|state| Check { name: "build".into(), state: *state, workflow: None, url: None }).collect();
        Pr {
            number: 1,
            state,
            url: "https://github.com/o/r/pull/1".into(),
            title: "t".into(),
            draft: false,
            mergeable: Mergeable::Yes,
            review: None,
            head: "feature".into(),
            base: "main".into(),
            checks: Checks::of(items),
            head_sha: String::new(),
        }
    }

    fn secs(count: u64) -> Duration {
        Duration::from_secs(count)
    }

    /// The watcher asked and told at `at`; the answer is `result`.
    fn asked(watcher: &mut Watcher, at: Instant, result: &Result<Option<Pr>, Error>) {
        assert!(watcher.due(at), "an ask that was not due");
        watcher.begin(at);
        watcher.record(at, result);
    }

    #[test]
    fn it_waits_15_seconds_while_checks_run_and_2_minutes_otherwise_and_longer_after_each_failure() {
        assert_eq!((interval(true, 0), interval(false, 0)), (secs(15), secs(120)));
        let busy: Vec<u64> = (0..9).map(|failures| interval(true, failures).as_secs()).collect();
        assert_eq!(busy, [15, 30, 60, 120, 240, 480, 960, 1800, 1800]);
        let quiet: Vec<u64> = (0..7).map(|failures| interval(false, failures).as_secs()).collect();
        assert_eq!(quiet, [120, 240, 480, 960, 1800, 1800, 1800]);
        assert_eq!(interval(false, u32::MAX), LONGEST, "no count of failures overflows it");
        assert!((0..40).all(|failures| interval(true, failures) >= secs(15)));
    }

    #[test]
    fn a_pull_request_that_is_open_with_checks_running_is_asked_about_every_15_seconds_and_no_sooner() {
        let start = Instant::now();
        let mut watcher = Watcher::new();
        assert!(watcher.due(start), "the first look is at once");
        let running = Ok(Some(pr(PrState::Open, &[CheckState::Passed, CheckState::Pending])));
        asked(&mut watcher, start, &running);
        assert_eq!(watcher.next_in(start), Some(secs(15)));
        assert!(!watcher.due(start + secs(14)));
        assert_eq!(watcher.next_in(start + secs(10)), Some(secs(5)));
        assert!(watcher.due(start + secs(15)));
        asked(&mut watcher, start + secs(15), &running);
        // They end: the checks are done, and it slows down to the pace of a quiet one.
        let done = Ok(Some(pr(PrState::Open, &[CheckState::Passed, CheckState::Failed])));
        asked(&mut watcher, start + secs(30), &done);
        assert!(!watcher.due(start + secs(30) + secs(119)));
        assert!(watcher.due(start + secs(30) + secs(120)));
    }

    #[test]
    fn a_branch_with_no_pull_request_a_closed_one_and_a_merged_one_are_looked_at_only_every_2_minutes() {
        let start = Instant::now();
        for found in [
            Ok(None),
            Ok(Some(pr(PrState::Closed, &[CheckState::Pending]))),
            Ok(Some(pr(PrState::Merged, &[CheckState::Pending]))),
            Ok(Some(pr(PrState::Open, &[]))),
            Ok(Some(pr(PrState::Open, &[CheckState::Passed]))),
        ] {
            let mut watcher = Watcher::new();
            asked(&mut watcher, start, &found);
            assert!(!watcher.due(start + secs(119)), "{found:?}");
            assert!(watcher.due(start + secs(120)), "{found:?}");
        }
    }

    #[test]
    fn nothing_is_asked_while_the_window_is_hidden_and_one_ask_when_it_is_shown_again() {
        let start = Instant::now();
        let mut watcher = Watcher::new();
        asked(&mut watcher, start, &Ok(None));
        watcher.set_visible(false);
        assert_eq!(watcher.next_in(start + secs(10_000)), None);
        assert!(!watcher.due(start + secs(10_000)));
        watcher.nudge();
        assert!(!watcher.due(start + secs(10_000)), "not even when the person has asked: they are not looking");
        watcher.set_visible(true);
        assert!(watcher.due(start + secs(10_000)), "shown again, after a long time: now");
        asked(&mut watcher, start + secs(10_000), &Ok(None));
        assert!(!watcher.due(start + secs(10_001)), "and only that once");
        // Hidden before the first ask: none either.
        let mut new = Watcher::new();
        new.set_visible(false);
        assert!(!new.due(start));
    }

    #[test]
    fn a_failure_is_waited_out_longer_each_time_and_a_good_answer_ends_it() {
        let start = Instant::now();
        let mut watcher = Watcher::new();
        let down = Err(Error::Offline { output: "no network".into() });
        let mut now = start;
        let mut waits = Vec::new();
        for _ in 0..6 {
            asked(&mut watcher, now, &down);
            let wait = watcher.next_in(now).unwrap();
            waits.push(wait.as_secs());
            assert!(!watcher.due(now + wait - secs(1)));
            now += wait;
        }
        assert_eq!(waits, [240, 480, 960, 1800, 1800, 1800]);
        asked(&mut watcher, now, &Ok(Some(pr(PrState::Open, &[CheckState::Pending]))));
        assert_eq!(watcher.next_in(now), Some(secs(15)), "it is as it was before the failures");
        // A failure while the checks were running starts from their pace, and not from the 2 minutes.
        asked(&mut watcher, now + secs(15), &Err(Error::Timeout { secs: 30 }));
        assert_eq!(watcher.next_in(now + secs(15)), Some(secs(30)));
    }

    #[test]
    fn a_failure_that_waiting_does_not_mend_is_not_tried_again_for_the_longest_time() {
        let start = Instant::now();
        for error in [Error::GhMissing, Error::GhNotSignedIn, Error::NoGithubRemote, Error::NotARepo] {
            let mut watcher = Watcher::new();
            asked(&mut watcher, start, &Err(error.clone()));
            assert_eq!(watcher.next_in(start), Some(LONGEST), "{error:?}");
        }
        let mut watcher = Watcher::new();
        asked(&mut watcher, start, &Err(Error::GhNotSignedIn));
        // The person signs in and presses the button: it is looked at, but no sooner than 15 seconds after the last.
        watcher.nudge();
        assert_eq!(watcher.next_in(start + secs(4)), Some(secs(11)));
        assert!(watcher.due(start + secs(15)));
    }

    #[test]
    fn a_nudge_asks_soon_but_never_less_than_15_seconds_after_the_last_ask() {
        let start = Instant::now();
        let mut watcher = Watcher::new();
        asked(&mut watcher, start, &Ok(None));
        watcher.nudge();
        assert!(!watcher.due(start + secs(14)));
        assert!(watcher.due(start + secs(15)), "pushed a minute ago: no need to wait the 2 minutes");
        asked(&mut watcher, start + secs(15), &Ok(None));
        assert!(!watcher.due(start + secs(16)), "the nudge was used up by the ask");
        // While the checks run, a nudge does not make it faster than it is.
        asked(&mut watcher, start + secs(135), &Ok(Some(pr(PrState::Open, &[CheckState::Pending]))));
        watcher.nudge();
        assert_eq!(watcher.next_in(start + secs(136)), Some(secs(14)));
    }

    #[test]
    fn asking_again_is_at_once_inside_the_least_wait_and_an_ask_that_is_out_is_waited_for_unless_it_is_given_up() {
        let start = Instant::now();
        let mut watcher = Watcher::new();
        asked(&mut watcher, start, &Ok(None));
        assert!(!watcher.due(start + secs(1)), "a quiet look is two minutes away");
        watcher.again();
        assert!(watcher.due(start + secs(1)), "another base was picked: the next look is now, not after the 15 seconds that two asks are kept apart");
        watcher.begin(start + secs(1));
        watcher.again();
        assert!(!watcher.due(start + secs(2)), "an ask that is out is waited for");
        watcher.give_up();
        assert!(watcher.due(start + secs(2)), "until the window gives it up, as it does for the old base");
    }

    #[test]
    fn an_ask_that_is_out_is_not_asked_again_until_it_is_back_or_is_lost() {
        let start = Instant::now();
        let mut watcher = Watcher::new();
        watcher.begin(start);
        assert!(!watcher.due(start));
        assert!(!watcher.due(start + secs(170)));
        assert!(watcher.due(start + secs(180)), "lost: another may go out");
        watcher.record(start + secs(40), &Ok(None));
        assert_eq!(watcher.next_in(start + secs(40)), Some(secs(120)), "it is counted from when it came back");
    }

    #[test]
    fn an_ask_that_is_given_up_is_not_waited_for_and_the_next_is_due_by_the_last_that_came_back() {
        let start = Instant::now();
        let mut watcher = Watcher::new();
        asked(&mut watcher, start, &Ok(Some(pr(PrState::Open, &[CheckState::Passed]))));
        watcher.begin(start + secs(130));
        watcher.nudge();
        assert!(!watcher.due(start + secs(131)), "an ask is out: no other until it is back");
        watcher.give_up();
        assert!(watcher.due(start + secs(131)), "given up it is not waited for 180 seconds as a lost one is, and the nudge asks at once");
        // Given up before the nudge, the quiet look is still counted from the last ask that came back.
        let mut quiet = Watcher::new();
        asked(&mut quiet, start, &Ok(None));
        quiet.begin(start + secs(100));
        quiet.give_up();
        assert_eq!(quiet.next_in(start + secs(100)), Some(secs(20)));
        // Nothing was out: it changes nothing.
        let before = quiet.next_in(start + secs(50));
        quiet.give_up();
        assert_eq!(quiet.next_in(start + secs(50)), before);
    }

    #[test]
    fn however_it_is_told_things_two_asks_are_never_less_than_15_seconds_apart_and_none_is_made_hidden() {
        let start = Instant::now();
        let mut watcher = Watcher::new();
        let results = [
            Ok(Some(pr(PrState::Open, &[CheckState::Pending]))),
            Ok(None),
            Err(Error::Offline { output: String::new() }),
            Ok(Some(pr(PrState::Open, &[CheckState::Passed]))),
            Err(Error::GhNotSignedIn),
            Ok(Some(pr(PrState::Merged, &[]))),
        ];
        let (mut last, mut count, mut hidden_asks) = (None::<Instant>, 0usize, 0usize);
        for tick in 0..3 * 60 * 60u64 {
            let now = start + secs(tick);
            // Hidden for a stretch, and pushed now and then.
            let hidden = (tick / 600) % 3 == 1;
            watcher.set_visible(!hidden);
            if tick % 97 == 0 {
                watcher.nudge();
            }
            if watcher.due(now) {
                hidden_asks += usize::from(hidden);
                if let Some(before) = last {
                    assert!(now - before >= secs(15), "asked again after {:?}", now - before);
                }
                last = Some(now);
                watcher.begin(now);
                watcher.record(now, &results[count % results.len()]);
                count += 1;
            }
        }
        assert_eq!(hidden_asks, 0);
        assert!(count > 20 && count < 3 * 60 * 60 / 15, "it asked {count} times in 3 hours");
    }

    #[test]
    fn a_branch_that_nobody_looks_at_is_asked_on_the_quiet_pace_while_its_checks_run_and_is_quick_again_when_its_tab_comes_to_the_front() {
        let start = Instant::now();
        let running = Ok(Some(pr(PrState::Open, &[CheckState::Pending])));
        let mut watcher = Watcher::new();
        watcher.set_background(true);
        asked(&mut watcher, start, &running);
        assert_eq!(watcher.next_in(start), Some(secs(120)), "a row of the list is no reason to ask every 15 seconds");
        assert!(!watcher.due(start + secs(119)));
        assert!(watcher.due(start + secs(120)));
        // The tab comes to the front while the checks still run: it is asked as a branch that is looked at is, counted from the last ask.
        watcher.set_background(false);
        assert_eq!(watcher.next_in(start + secs(10)), Some(secs(5)));
        assert!(watcher.due(start + secs(20)));
        // A failure is waited out on the same scale in the background as anywhere, and a hidden window asks nothing either way.
        let mut failing = Watcher::new();
        failing.set_background(true);
        asked(&mut failing, start, &Err(Error::Timeout { secs: 30 }));
        assert_eq!(failing.next_in(start), Some(secs(240)));
        failing.set_visible(false);
        assert_eq!(failing.next_in(start), None);
    }
}
