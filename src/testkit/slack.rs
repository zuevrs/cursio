//! Tests only: how much longer than a quiet Mac a test may wait (fix152, b482).
//!
//! Our own runner is the Mac mini at nice 10, with thirteen thousand tests in one run and a load of ten to thirty from the builds and the other jobs
//! beside it. A test that says "this took under two seconds" or "the line came within five" is true on a quiet machine and false there, with
//! nothing wrong in the code, and a red that is not the code's makes everyone stop reading the reds that are. So a bound that is a TIME goes
//! through `slack_for`: the number of seconds that a quiet machine needs, times the slack of the machine that runs the test.
//!
//! The slack is the number in `CURSIO_TEST_SLACK` (a whole number from 1 to `MOST`; anything else is 1). `.github/workflows/ci.yml` sets it to
//! 3 for the `linux` and `macos` jobs and for nothing else, so the gate and the local runs, which are made on a machine that is watched, keep the bounds
//! they were written with and a bound that is too tight for them still shows. What is stretched is an UPPER bound or a DEADLINE: how long a test
//! may take, how long it waits for a state. What is never stretched: a LOWER bound (a pause that the program must make), what the program does
//! with time (its own pauses and cuts: `Duration`s that a test hands to the code are the code's; the one exception is the limit that the three hang
//! tests of `gitops/unhappy_repos_tests.rs` give a git, which is also the time that git needs to start and run the hook that is meant to hang),
//! and the line speed of a stand-in (the code
//! takes a line that brings under `LIVE_BYTES_A_SECOND` for a silent one, so a test that slows its stand-in down by the slack must keep the
//! bytes a second above that floor: it changes its PACE, with the size of what it sends, not its speed). A test of the pace of a server or of a
//! heartbeat takes the pace from `slack_for` and waits for the state that it makes.
//!
//! A bound that has to stay UNDER something (a stand-in's `sleep 30`, the limit that the call was given, the default that a test turned down) takes
//! `slack_below(bound, that)`: stretched, but never to the thing that it tells the call from.
//!
//! `src/clock_rules.rs` is the lint that keeps a new bound from going in bare.

use std::num::IntErrorKind;
use std::sync::OnceLock;
use std::time::Duration;

/// The variable that says it.
pub const VARIABLE: &str = "CURSIO_TEST_SLACK";

/// The most that the slack can be: a number that is typed too large must not turn a minute of waiting into an hour for a test that fails.
pub const MOST: u32 = 20;

/// How many times the bounds of a quiet machine this machine gives a test: `CURSIO_TEST_SLACK`, read once, 1 when it is not there or not a number.
pub fn slack() -> u32 {
    static SLACK: OnceLock<u32> = OnceLock::new();
    *SLACK.get_or_init(|| read(std::env::var(VARIABLE).ok().as_deref()))
}

/// `bound`, the time that a quiet machine needs, times the slack of this one. It never wraps: a bound that does not fit is the largest there is.
pub fn slack_for(bound: Duration) -> Duration {
    stretched(bound, slack())
}

/// `slack_for(bound)`, but never up to `ceiling`: for a bound that has to tell the call from a wait that it must NOT make. A call that is ended for
/// its limit of a second is told from one that ran to the end of a stand-in's `sleep 30` by a bound of ten seconds, and that bound, stretched to
/// thirty, would let the call that waited the thirty out pass. The most it is stretched to is nine tenths of `ceiling`; a bound that is already
/// that long or longer is kept as it is (the slack cannot help a test that is that tight, and it does not make it tighter).
pub fn slack_below(bound: Duration, ceiling: Duration) -> Duration {
    stretched_below(bound, slack(), ceiling)
}

/// What `slack_for` is, for a slack that is given (the tests of the arithmetic cannot set the variable of the process that runs them).
fn stretched(bound: Duration, slack: u32) -> Duration {
    bound.saturating_mul(slack)
}

/// What `slack_below` is, for a slack that is given.
fn stretched_below(bound: Duration, slack: u32, ceiling: Duration) -> Duration {
    let room = ceiling.saturating_sub(ceiling / 10);
    if bound >= room { bound } else { stretched(bound, slack).min(room) }
}

/// The slack that a text says: a whole number is itself, between 1 and `MOST`; nothing, a word, a sign, a fraction and 0 are 1; a number too large for
/// a number at all is `MOST` (it was meant to be large).
fn read(text: Option<&str>) -> u32 {
    let Some(text) = text.map(str::trim) else { return 1 };
    match text.parse::<u64>() {
        Ok(number) => number.clamp(1, u64::from(MOST)) as u32,
        Err(why) if *why.kind() == IntErrorKind::PosOverflow => MOST,
        Err(_) => 1,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn nothing_is_a_slack_of_one() {
        assert_eq!(read(None), 1);
        assert_eq!(read(Some("")), 1);
        assert_eq!(read(Some("   ")), 1);
    }

    #[test]
    fn a_whole_number_is_itself() {
        assert_eq!(read(Some("1")), 1);
        assert_eq!(read(Some("3")), 3);
        assert_eq!(read(Some(" 3\n")), 3);
        assert_eq!(read(Some("+4")), 4);
        assert_eq!(read(Some("007")), 7);
        assert_eq!(read(Some("20")), MOST);
    }

    #[test]
    fn a_word_or_a_fraction_is_a_slack_of_one() {
        for text in ["three", "high", "3x", "x3", "2.5", "1e1", "0x10", "inf", "NaN", "\u{663}", "3 3"] {
            assert_eq!(read(Some(text)), 1, "{text:?}");
        }
    }

    #[test]
    fn zero_and_a_negative_number_are_a_slack_of_one() {
        assert_eq!(read(Some("0")), 1);
        assert_eq!(read(Some("-0")), 1);
        assert_eq!(read(Some("-3")), 1);
        assert_eq!(read(Some("-99999999999999999999999999")), 1);
    }

    #[test]
    fn a_huge_number_is_the_most_and_not_a_wrap() {
        assert_eq!(read(Some("21")), MOST);
        assert_eq!(read(Some("1000")), MOST);
        assert_eq!(read(Some("4294967296")), MOST, "a number just past u32 must not wrap to a small one");
        assert_eq!(read(Some("18446744073709551616")), MOST, "a number just past u64");
        assert_eq!(read(Some("99999999999999999999999999999999")), MOST);
    }

    #[test]
    fn the_most_is_twenty() {
        assert_eq!(MOST, 20);
    }

    #[test]
    fn a_bound_is_its_slack_times_and_never_wraps() {
        let two = Duration::from_secs(2);
        assert_eq!(stretched(two, 1), two);
        assert_eq!(stretched(two, 3), Duration::from_secs(6));
        assert_eq!(stretched(Duration::from_millis(250), 3), Duration::from_millis(750));
        assert_eq!(stretched(Duration::ZERO, MOST), Duration::ZERO);
        assert_eq!(stretched(Duration::MAX, MOST), Duration::MAX, "a bound that does not fit is the largest, not a small one");
        assert_eq!(stretched(Duration::from_secs(u64::MAX / 2), 3), Duration::MAX);
    }

    #[test]
    fn a_bound_that_must_stay_under_a_wait_is_stretched_to_nine_tenths_of_it_at_the_most() {
        let (ten, thirty) = (Duration::from_secs(10), Duration::from_secs(30));
        assert_eq!(stretched_below(ten, 1, thirty), ten, "no slack, no change");
        assert_eq!(stretched_below(ten, 2, thirty), Duration::from_secs(20));
        assert_eq!(stretched_below(ten, 3, thirty), Duration::from_secs(27), "three times ten is the wait itself: nine tenths of it is the most");
        assert_eq!(stretched_below(ten, MOST, thirty), Duration::from_secs(27));
        assert!(stretched_below(ten, MOST, thirty) < thirty, "never as long as the wait that it must tell the call from");
        // A bound that is already as long as the room, or longer, is kept: the slack does not make a test tighter, and does not loosen it past what it pins.
        assert_eq!(stretched_below(Duration::from_secs(27), 3, thirty), Duration::from_secs(27));
        assert_eq!(stretched_below(Duration::from_secs(29), 3, thirty), Duration::from_secs(29));
        assert_eq!(stretched_below(thirty, 3, thirty), thirty);
        assert_eq!(stretched_below(Duration::from_secs(5), 3, Duration::ZERO), Duration::from_secs(5));
        assert_eq!(stretched_below(Duration::ZERO, 3, thirty), Duration::ZERO);
        assert_eq!(stretched_below(Duration::from_millis(250), 3, Duration::from_secs(1)), Duration::from_millis(750));
        assert_eq!(stretched_below(Duration::from_millis(400), 3, Duration::from_secs(1)), Duration::from_millis(900));
        assert_eq!(stretched_below(ten, 3, Duration::MAX), Duration::from_secs(30), "a wait that does not end is no ceiling that the slack could reach");
    }

    #[test]
    fn the_slack_of_the_process_is_what_its_variable_says() {
        let said = std::env::var(VARIABLE).ok();
        assert_eq!(slack(), read(said.as_deref()), "{VARIABLE}={said:?}");
        assert!((1..=MOST).contains(&slack()));
        let bound = Duration::from_secs(5);
        assert_eq!(slack_for(bound), stretched(bound, slack()));
        assert!(slack_for(bound) >= bound, "a bound is never made shorter");
        let ceiling = Duration::from_secs(8);
        assert_eq!(slack_below(bound, ceiling), stretched_below(bound, slack(), ceiling));
        assert!(slack_below(bound, ceiling) >= bound.min(ceiling) && slack_below(bound, ceiling) <= slack_for(bound));
        // The two names that a test writes are the kit's, as `crate::testkit` gives them.
        assert_eq!(crate::testkit::slack(), slack());
        assert_eq!(crate::testkit::slack_for(bound), slack_for(bound));
        assert_eq!(crate::testkit::slack_below(bound, ceiling), slack_below(bound, ceiling));
    }

    /// The text of one job of the workflow: from its own line to the next job's.
    fn job_of(workflow: &str, job: &str) -> String {
        let head = format!("  {job}:");
        let mut lines = workflow.lines().skip_while(|line| *line != head);
        assert!(lines.next().is_some(), "ci.yml has no job {job}");
        lines.take_while(|line| !(line.starts_with("  ") && !line.starts_with("   ") && line.trim_end().ends_with(':'))).collect::<Vec<_>>().join("\n")
    }

    /// The lines of the `env:` of a job (the one at the job's own indent: four spaces), as `NAME: value`.
    fn env_of(job: &str) -> Vec<String> {
        let mut lines = job.lines().skip_while(|line| *line != "    env:");
        lines.next();
        lines.take_while(|line| line.starts_with("      ")).map(|line| line.trim().to_string()).collect()
    }

    #[test]
    fn the_workflow_gives_the_linux_and_macos_jobs_a_slack_of_three_and_no_other_job_or_run() {
        let workflow = std::fs::read_to_string(concat!(env!("CARGO_MANIFEST_DIR"), "/.github/workflows/ci.yml")).expect("ci.yml");
        let wanted = format!("{VARIABLE}: \"3\"");
        for job in ["linux", "macos"] {
            let env = env_of(&job_of(&workflow, job));
            assert!(env.contains(&wanted), "the {job} job wants `{wanted}` in its env:, it has {env:?}");
        }
        let dependencies = job_of(&workflow, "dependencies");
        assert!(!dependencies.contains(VARIABLE), "the dependencies job runs no test of ours and says no slack");
        let top = workflow.split("\njobs:").next().expect("the part before the jobs");
        assert!(!top.contains(VARIABLE), "the slack is for the two jobs that run tests, not for the whole workflow (a job of the future would have it too)");
        assert_eq!(workflow.matches(VARIABLE).count(), 2, "one line for each of the two jobs, and no other mention (a step would hide it)");
    }
}
