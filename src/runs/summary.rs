//! What the history of one Automation comes to over a period of time: how many runs were made and how they ended, why some were not made, what is
//! known of their findings, and what they used. It is counted from the lines of the local history file and from nothing else: no model reads it,
//! no run that left no line is guessed at, and no cost is worked out from a time.
//!
//! - A run is one however many lines the file holds of it (the last line of an id is the run), a line of another Automation is not it, and the
//!   guard's line (`Run::is_guard`) is no run.
//! - A period is a stretch of time back from `now`, in seconds of the instants that the file holds, and a run belongs to it by when it began. A change
//!   of time zone moves no run in or out of it, and the night the clocks go back, when one hour of the clock comes twice, makes no two runs one.
//!   A run that began after `now` (its line was written by a clock that was ahead and has been put back) is in no stretch back from now, and what it
//!   used is not a use of that stretch: it is in `Period::All`, and in the period that holds it once `now` has reached it.
//! - A run that a start of the server found going with no seat on its line is not known to have started (`Run::start_unknown`): the line was written
//!   before its pane was asked for, and the server stopped before the line said more. It is counted by itself (`Summary::start_unknown`), and is no run
//!   made, no failure and no finding, for none of that is known of it. It may have started an agent that used something, so it stays among the runs that
//!   time, tokens and cost are told of, and is one of them that they are not told of: their totals say how many runs they are known for. A run that a
//!   start of the server ended after its seat was written is a run that went on and failed, but the end of its line is when the server was found
//!   stopped, so its time is not told (`Run::end_unknown`).
//! - The file keeps the newest `MOST_RUNS` runs of ALL Automations and lets the quiet ones go first (`forget_oldest`). When it is full what it holds may
//!   be less than what happened, and the summary says so (`may_be_less`) and not that nothing else happened.
//! - A check may explicitly report its result. Quiet checks found nothing. Never infer a finding from a note.
//! - Usage is told per measure, each in its own unit, with how many of the runs it was told of (`Measure`). A run's time is its end less its start,
//!   where it has both, and, in a period back from `now`, where the end is not after `now`: an end that a clock which was ahead wrote is no time that
//!   has gone by, so that run is counted by its start and its time is told when `now` reaches the end. Tokens and cost are told of the runs whose line
//!   holds them (`Run::spent`: what the agent recorded when the run ended), each of its own runs as the others, and a sum is of those runs alone. A run
//!   that was skipped or whose check printed nothing started no agent and is not one that they could be told of; one that goes on, one from before the
//!   line held them and one whose agent recorded none are told of nothing, which is not zero. A time is never turned into either.

use super::{Blame, MOST_RUNS, Run, Status};
use std::collections::HashMap;

/// How far back a summary looks.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Period {
    Day,
    Week,
    Month,
    /// Everything that the history holds.
    All,
}

impl Period {
    /// The choices in the order that they are offered.
    pub const CHOICES: [Period; 4] = [Period::Day, Period::Week, Period::Month, Period::All];

    /// How many seconds back from now it looks, or none for everything that the history holds. A period is a stretch of seconds and not a number of
    /// calendar days, so that a day of 23 or 25 hours is no different from another.
    pub fn seconds(self) -> Option<i64> {
        match self {
            Period::Day => Some(24 * 3600),
            Period::Week => Some(7 * 24 * 3600),
            Period::Month => Some(30 * 24 * 3600),
            Period::All => None,
        }
    }

    /// The word that a script and a probe name it by.
    pub fn word(self) -> &'static str {
        match self {
            Period::Day => "day",
            Period::Week => "week",
            Period::Month => "month",
            Period::All => "all",
        }
    }
}

/// How the failed runs failed, by whose failure each was (`Blame`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Failures {
    /// The run's own, and a run that was still going at its time limit.
    pub itself: usize,
    pub provider: usize,
    pub limit: usize,
    pub network: usize,
}

impl Failures {
    pub fn all(&self) -> usize {
        self.itself + self.provider + self.limit + self.network
    }
}

/// Why a run was not made, as the line that says so tells (`skip_reason`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SkipReason {
    /// The run before it was still going.
    StillGoing,
    /// Its time came while Cursio's background server was off, and it was too late to make up.
    Missed,
    /// It had started as many times as a chain of Automations that follow one another lets it, and the chain stopped there.
    Chain,
    /// More pull requests came at once than start a run at once.
    Burst,
    /// GitHub could not be asked.
    GithubDown,
    /// A line that is a skipped run and says none of these.
    Other,
}

/// Why a skipped run was not made. What the line says tells it: the sentences are the scheduler's own (`scheduler::Engine::skip`), not what an agent said,
/// and a note that no sentence here knows is `Other` and not any of the rest. The sentence comes first because a run that was skipped for the run before it can
/// have been due as a catch-up (`why` says `catch-up`), and it was not missed. A test drives the engine into each of the three it can be driven into
/// (`scheduler::summary_tests`), so that a sentence that is changed there is not lost here.
pub fn skip_reason(run: &Run) -> SkipReason {
    let note = run.note.as_deref().unwrap_or_default();
    if note.contains("was still going") {
        SkipReason::StillGoing
    } else if note.contains("chain of Automations") {
        SkipReason::Chain
    } else if run.why == "catch-up" {
        SkipReason::Missed
    } else if run.why == "github" && note.contains("came at the same time") {
        SkipReason::Burst
    } else if run.why == "github" {
        SkipReason::GithubDown
    } else {
        SkipReason::Other
    }
}

/// How many runs were not made, by why.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Skips {
    pub still_going: usize,
    pub missed: usize,
    pub chain: usize,
    pub burst: usize,
    pub github_down: usize,
    pub other: usize,
}

impl Skips {
    pub fn all(&self) -> usize {
        self.still_going + self.missed + self.chain + self.burst + self.github_down + self.other
    }

    /// The count of one reason (the tests ask it by reason; the page reads the fields).
    #[cfg(test)]
    pub fn of(&self, reason: SkipReason) -> usize {
        match reason {
            SkipReason::StillGoing => self.still_going,
            SkipReason::Missed => self.missed,
            SkipReason::Chain => self.chain,
            SkipReason::Burst => self.burst,
            SkipReason::GithubDown => self.github_down,
            SkipReason::Other => self.other,
        }
    }

    fn add(&mut self, reason: SkipReason) {
        let count = match reason {
            SkipReason::StillGoing => &mut self.still_going,
            SkipReason::Missed => &mut self.missed,
            SkipReason::Chain => &mut self.chain,
            SkipReason::Burst => &mut self.burst,
            SkipReason::GithubDown => &mut self.github_down,
            SkipReason::Other => &mut self.other,
        };
        *count += 1;
    }
}

/// What is known of what the runs found. Only an explicit outcome is counted; the rest is not known, which is not the same as none.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Findings {
    /// Number of runs reporting at least one finding, not the number of individual findings.
    pub found: usize,
    /// Runs whose free check printed nothing: it is told that there was nothing to do, and nothing was started.
    pub none: usize,
    /// Runs that started something and left no outcome in a structured way: what they found, if anything, is not known.
    pub unknown: usize,
}

/// One measure of what the runs used, in one unit, and how many of the runs it is told of. It is the sum over the runs that it is told of only, never
/// an average carried over the rest: a total of 12 of 14 runs is a total of 12.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Measure {
    /// The sum, or none where it is told of no run: not zero.
    pub total: Option<u64>,
    /// How many runs it is told of.
    pub covered: usize,
    /// Of how many runs that started something and could have it.
    pub of: usize,
}

impl Measure {
    fn add(&mut self, value: u64) {
        self.total = Some(self.total.unwrap_or(0).saturating_add(value));
        self.covered += 1;
    }

    /// Every run that could have it has it.
    pub fn is_whole(&self) -> bool {
        self.covered == self.of
    }
}

/// What the runs of an Automation used, a measure each, in units that are never added together.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Usage {
    /// How long they ran, in seconds: a run's end less its start, told of the runs whose end is not before their start and, in a period back from now, not
    /// after now. Runs that overlap each add their own time, as two agents at work each use theirs.
    pub time: Measure,
    /// Tokens that the agents counted, of the runs whose line holds them. A run that goes on or has none recorded is not covered.
    pub tokens: Measure,
    /// What the agents themselves recorded as the cost, in billionths of a dollar, of the runs whose line holds it. It is not worked out from a time, from tokens or from a price.
    pub cost: Measure,
}

/// What the history of one Automation comes to over a period.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Summary {
    pub period: Period,
    /// The time that the period begins at, or none for all of the history.
    pub since: Option<i64>,
    /// Distinct runs that were made: a run that started something, one whose check printed nothing, and one that was started and is not over. A run that
    /// was not made is a skip, and the guard's line is none.
    pub runs: usize,
    pub said: usize,
    pub quiet: usize,
    /// Still going, or waiting on the person, when the history was last written.
    pub going: usize,
    pub failed: Failures,
    pub skipped: Skips,
    /// Runs that the server stopped on before their pane was known (`Run::start_unknown`): they may have started an agent and may not. They are in none
    /// of the counts above and in no finding, and only among the runs that the measures of use are of (`Measure::of`), where they are runs that those are
    /// not known for.
    pub start_unknown: usize,
    pub findings: Findings,
    pub usage: Usage,
    /// The history is full, so that it may hold less than happened (`MOST_RUNS`).
    pub may_be_less: bool,
}

impl Summary {
    /// The summary of the Automation `name` over `period`, as `history` (all Automations, in any order) stands at `now`. A period is the seconds from its
    /// beginning to `now` and no further: a run that began after `now` is counted by `Period::All` alone, and a run that ended after `now` is counted by
    /// when it began and is told no time in a period (`Period::All` tells the end as it was written).
    pub fn of(history: &[Run], name: &str, period: Period, now: i64) -> Summary {
        let since = period.seconds().map(|back| now.saturating_sub(back));
        // The last line of an id is the run: a file that was not tidied holds a line for each thing that changed in a run.
        let mut once: HashMap<u64, &Run> = HashMap::new();
        for run in history.iter().filter(|run| run.schedule == name && !run.is_guard()) {
            once.insert(run.id, run);
        }
        let mut summary = Summary {
            period,
            since,
            runs: 0,
            said: 0,
            quiet: 0,
            going: 0,
            failed: Failures::default(),
            skipped: Skips::default(),
            start_unknown: 0,
            findings: Findings::default(),
            usage: Usage { time: Measure::default(), tokens: Measure::default(), cost: Measure::default() },
            may_be_less: history.len() >= MOST_RUNS,
        };
        let mut started = 0;
        // Whether an instant has gone by as the clock reads: any instant, for all of the history, and one that is not after `now`, for a period back from it.
        let gone_by = |at: i64| since.is_none() || at <= now;
        for run in once.values().filter(|run| since.is_none_or(|since| (since..=now).contains(&run.started))) {
            if run.start_unknown() {
                // It may have started an agent that used something, so it stays among the runs that what the agents used is told of, as one that
                // it is not: its use is never a zero.
                summary.start_unknown += 1;
                started += 1;
                continue;
            }
            match run.status {
                Status::Skipped => {
                    summary.skipped.add(skip_reason(run));
                    continue;
                }
                Status::Quiet => {
                    summary.quiet += 1;
                    summary.findings.none += 1;
                    summary.runs += 1;
                    continue;
                }
                Status::Done => summary.said += 1,
                Status::Failed => match run.blame() {
                    Blame::Itself => summary.failed.itself += 1,
                    Blame::Provider => summary.failed.provider += 1,
                    Blame::Limit => summary.failed.limit += 1,
                    Blame::Network => summary.failed.network += 1,
                },
                Status::TimedOut => summary.failed.itself += 1,
                Status::Running | Status::NeedsYou => summary.going += 1,
            }
            summary.runs += 1;
            match run.finding {
                Some(true) => summary.findings.found += 1,
                Some(false) => summary.findings.none += 1,
                None => summary.findings.unknown += 1,
            }
            started += 1;
            // A time is a run's end less its start. A run that has no end (it goes on, or its line was cut), or whose end is before its start (a clock that
            // was put back), has none: nothing is made up for it. Nor has a run in a period back from now whose end is after now (a clock that was ahead
            // wrote the end and has been put back): that is no time that has gone by, and the part of it before now is not made into one. The run is
            // still counted, by its start, as one that the time is not known of yet; it is told when now reaches the end.
            if let Some(end) = run.finished.filter(|end| *end >= run.started && gone_by(*end) && !run.end_unknown()) {
                summary.usage.time.add((end - run.started) as u64);
            }
            // What the agent recorded is a fact of the run, whenever it was written; a recorded zero is told as a zero, and what was not recorded is not told.
            if let Some(spent) = run.spent {
                if let Some(tokens) = spent.tokens {
                    summary.usage.tokens.add(tokens);
                }
                if let Some(nanos) = spent.cost_nanos {
                    summary.usage.cost.add(nanos);
                }
            }
        }
        summary.usage.time.of = started;
        summary.usage.tokens.of = started;
        summary.usage.cost.of = started;
        summary
    }

    /// Nothing was made, skipped or left not known to have started in the period.
    pub fn is_empty(&self) -> bool {
        self.runs == 0 && self.skipped.all() == 0 && self.start_unknown == 0
    }
}
