//! What wakes a trigger, told apart from what does not, and the moments of a time.
//!
//! A trigger waits for one thing, said in the words of an Automation (`schedule::Spec`): a TIME (`every 6h`, `daily 09:00`, a cron line, `at 2026-12-30 09:00`), a CHANGE OF FILES in its project
//! (`on file_changed "src/**/*.rs"`), or a PULL REQUEST (`on github pr_opened`). What an Automation may also wait for, another agent's turn or its failure, is refused: an assistant that starts when
//! an agent ends could be started by its own run, and a chain of runs is what the limits are there to stop.
//!
//! Nothing here asks a model for anything. For a time it is arithmetic on the clock, and it is arithmetic that keeps three promises: a moment is handled ONCE (the cursor `Cursor::handled` only
//! goes up), a computer that slept through moments does not run them one after the other (`moment` names the latest and counts the rest, and `ON_TIME` says how late is still on time), and a clock
//! that is put back does not hand the same moment out again (the cursor stays ahead until the clock catches up).

use super::Fault;
use crate::gitops::PrEvent;
use crate::schedule::{self, Spec};
use crate::zone::Zone;

/// How late, in seconds, a moment may be handled and still be the moment itself: a scheduler that was busy, a restart. A moment later than this was missed, and is not run (`Skip::Missed`).
pub const ON_TIME: i64 = 5 * 60;
/// Start with a short window for dense calendars. Sparse calendars may need a longer search.
const LOOK_BACK: i64 = 2 * crate::zone::DAY;
/// The most moments that are walked through in one look.
const MOST_STEPS: usize = 5_000;
/// The most files' worth of glob that is accepted, in bytes.
const MOST_GLOB: usize = 200;
/// How many seconds a pull request heard once is the same news if it is heard again: a feed that delivers twice, two schedulers that listen to the same project. A later one is news again (checks that fail
/// again on a new commit are the same number).
pub const GITHUB_MEMORY: i64 = 30 * 60;
/// How many pull requests that one look at GitHub makes a run of: the rest is told once, and left.
pub const GITHUB_AT_ONCE: usize = 1;

/// The three ways to say when that a person is offered most, in the words of an Automation: a time of day on weekdays, every hour, and a change in the files of the Project. A person reads
/// what is put in the line, and changes it as they like; each of them is accepted by `Source::parse`.
pub const WHEN_DAILY: &str = "daily 09:00";
pub const WHEN_WEEKDAYS: &str = "weekdays 09:00";
pub const WHEN_FOUR_HOURS: &str = "every 4h";
pub const WHEN_MINUTE: &str = "every 1m";
pub const WHEN_HOURLY: &str = "every 1h";
pub const WHEN_FILES: &str = r#"on file_changed "src/**""#;

/// The same preset is used for creation and for checking a saved rule.
pub(crate) const CHECK_IN: &str = tr_const!("Summarize changes in this Project over the last four hours. Read only local commits and uncommitted changes. Skip generated files, formatting and repeats. If anything matters, briefly explain what changed and flag any risks in this Thread. Otherwise say nothing needs attention. Do not edit files or contact anyone.");

pub(crate) fn check_in_tasks() -> [&'static str; 2] {
    [CHECK_IN, crate::i18n::text_for(crate::i18n::Lang::Ru, CHECK_IN)]
}

pub(crate) const SWEEP: &str = tr_const!("Review the attached active work in this Project. Summarize what needs my answer, what is running, what stalled and what needs review. Do not edit files or contact anyone.");

pub(crate) fn sweep_tasks() -> [&'static str; 2] {
    [SWEEP, crate::i18n::text_for(crate::i18n::Lang::Ru, SWEEP)]
}

/// What a trigger waits for.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Source {
    /// A time: `every`, a calendar, or one moment.
    Time(Spec),
    /// Files of the project that `glob` names change and stay as they are for `debounce` seconds.
    Files { glob: String, debounce: i64 },
    /// A pull request is news on GitHub.
    Github(PrEvent),
}

impl Source {
    /// What the words say, for a trigger that is read from the file: a one-time moment that has gone by is still read.
    pub fn parse(when: &str) -> Result<Source, Fault> {
        Source::of(Spec::parse(when).map_err(|error| Fault::Text(error.pointed(when)))?)
    }

    /// What the words say, for a trigger that is being made: a one-time moment that has gone by is refused.
    pub fn parse_new(when: &str, now: i64, zone: &Zone) -> Result<Source, Fault> {
        Source::of(Spec::parse_as_of(when, now, zone).map_err(|error| Fault::Text(error.pointed(when)))?)
    }

    fn of(spec: Spec) -> Result<Source, Fault> {
        match spec {
            Spec::Every(_) | Spec::At(_) | Spec::Once { .. } => Ok(Source::Time(spec)),
            Spec::FileChanged { glob, debounce } => {
                let glob = glob_in_project(&glob)?;
                Ok(Source::Files { glob, debounce })
            }
            Spec::Github { event } => Ok(Source::Github(event)),
            Spec::AgentDone { .. } | Spec::AgentFailed { .. } => {
                Err(Fault::Unsupported("an assistant does not start when another agent ends or fails: that could make runs that start runs. Use a time, a change of files or GitHub"))
            }
        }
    }

    pub fn is_time(&self) -> bool {
        matches!(self, Source::Time(_))
    }
}

/// The glob as it is looked for, or why it cannot be: it names files INSIDE the project, written from the project's folder, so that nothing outside it is ever looked at.
fn glob_in_project(glob: &str) -> Result<String, Fault> {
    let bad = |why: &str| Err(Fault::Text(format!("the files `{glob}` cannot be watched: {why}")));
    let plain = glob.trim_start_matches("./");
    if plain.is_empty() {
        return bad("it names nothing");
    }
    if plain.len() > MOST_GLOB {
        return bad("it is too long");
    }
    if plain.starts_with('/') || plain.contains('\\') || plain.as_bytes().get(1) == Some(&b':') || plain.starts_with('~') {
        return bad("write them from the project's folder, such as src/**/*.rs");
    }
    if plain.split('/').any(|part| part == "..") || plain.chars().any(char::is_control) {
        return bad("a glob may not leave the project's folder");
    }
    Ok(plain.to_string())
}

/// A moment of a time that is due: when it was due, how late it is now, and how many earlier ones were passed over before it (at least that many where there were too many to count).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Moment {
    pub due: i64,
    pub late: i64,
    pub passed: u32,
}

impl Moment {
    /// Whether it is the moment itself and not one that was missed.
    pub fn on_time(&self) -> bool {
        self.late <= ON_TIME
    }
}

/// The latest moment of `spec` at or before `now` that was not handled yet, counting from `handled`, the latest that was. None where nothing is due.
///
/// Five elapsed moments produce one candidate and four earlier skips. A rollback never moves the cursor.
pub fn moment(spec: &Spec, zone: &Zone, handled: i64, now: i64) -> Option<Moment> {
    if handled >= now {
        return None;
    }
    let from = handled;
    match spec {
        Spec::Every(seconds) => {
            if *seconds <= 0 {
                return None;
            }
            // Saturate the display count only. A capped multiplier would replay a long gap in batches.
            let elapsed = now.abs_diff(from);
            let period = *seconds as u64;
            let passed = (elapsed / period).checked_sub(1)?.min(u64::from(u32::MAX)) as u32;
            let late = (elapsed % period) as i64;
            Some(Moment { due: now - late, late, passed })
        }
        Spec::At(_) => {
            let first = schedule::next_after(spec, from, zone).filter(|at| *at <= now)?;
            let mut start = now.saturating_sub(LOOK_BACK);
            // Expand only until the window includes a due instant, even for a monthly or yearly rule.
            let mut latest = loop {
                if start < first {
                    break first;
                }
                if let Some(at) = schedule::next_after(spec, start, zone).filter(|at| *at <= now) {
                    break at;
                }
                start = start.saturating_sub(now.saturating_sub(start));
            };
            // Count the older slots as well while there is room in the scan budget.
            // Start the recent window first so a long sleep can never displace the latest tick.
            let window = latest;
            let mut passed = 0u32;
            for _ in 0..MOST_STEPS {
                let Some(next) = schedule::next_after(spec, latest, zone).filter(|at| *at <= now) else { break };
                latest = next;
                passed += 1;
            }
            let mut earlier = first;
            while earlier < window {
                passed = passed.saturating_add(1);
                if passed as usize >= MOST_STEPS {
                    break;
                }
                let Some(next) = schedule::next_after(spec, earlier, zone) else { break };
                earlier = next;
            }
            Some(Moment { due: latest, late: now - latest, passed })
        }
        Spec::Once { .. } => {
            let at = schedule::instant_of(spec, zone)?;
            (from < at && at <= now).then_some(Moment { due: at, late: now - at, passed: 0 })
        }
        Spec::FileChanged { .. } | Spec::AgentDone { .. } | Spec::AgentFailed { .. } | Spec::Github { .. } => None,
    }
}

/// When a time is next due, counting from where it stands: for a screen, and nothing more. Where something is due already it is that moment, which is in the past.
pub fn next_due(spec: &Spec, zone: &Zone, handled: i64, _now: i64) -> Option<i64> {
    match spec {
        Spec::Every(seconds) => handled.checked_add(*seconds).filter(|due| *due > handled),
        Spec::Once { .. } => schedule::instant_of(spec, zone).filter(|at| *at > handled),
        _ => schedule::next_after(spec, handled, zone),
    }
}

/// The key of a moment: the instant, so that the same moment is the same key whatever the clock did.
pub fn time_key(due: i64) -> String {
    format!("time:{due}")
}

/// A new fingerprint must stay put for the full quiet period. A clock set back starts that wait again.
pub(super) fn stable_change(pending: &mut Option<(String, i64)>, fingerprint: &str, now: i64, debounce: i64) -> bool {
    if let Some((seen, since)) = pending && seen == fingerprint && now >= *since {
        return now.saturating_sub(*since) >= debounce;
    }
    *pending = Some((fingerprint.to_string(), now));
    debounce == 0
}

/// A rollback starts observation again instead of waiting for a future wall clock.
pub(super) fn retry_pending(settled: i64, now: i64, delay: i64) -> bool {
    now >= settled && now.saturating_sub(settled) < delay
}

/// The key of a change of files: the start of its fingerprint, which is of the CONTENT of the files and nothing else.
pub fn files_key(fingerprint: &str) -> String {
    format!("files:{}", fingerprint.get(..24).unwrap_or(fingerprint))
}

/// The key of news of a pull request.
pub fn github_key(event: PrEvent, number: u64) -> String {
    format!("github:{}:#{number}", event.word())
}
