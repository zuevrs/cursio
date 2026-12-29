//! What happens to the pull requests of a project on GitHub, for the Automations that wait for it (`on github pr_opened`): a pull request is opened, a review of one is asked of the person, or the checks of one of
//! their own pull requests fail.
//!
//! GitHub is asked the way the card of a pull request asks it: through the `gh` that the person has signed in with (`pr_list`), in the folder of their project. Cursio calls no address of GitHub itself and never
//! reads or sends a token, and nothing here listens for GitHub to knock, so no door of this computer is open to anyone. `@me` is said to `gh`, and GitHub says who that is.
//!
//! An event is what is new in an answer compared with the one before (`Seen::learn`). The first look at a project only says what is there: a pull request that was open before an Automation was switched on
//! starts nothing. A look that fails (no `gh`, nobody signed in, no GitHub remote, no network) changes nothing that was known and comes back as a `LookTrouble`, whose short name holds while the cause does, so that
//! it is told once and not at every look.

use super::gh::checks_of;
use super::pr_list::{self, Ask, Row, RunGh};
use super::{CheckState, Error};
use std::collections::BTreeSet;
use std::path::Path;

/// What an Automation can wait for on GitHub.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum PrEvent {
    /// A pull request is opened in the repository of the project, by anyone (a draft too).
    Opened,
    /// A review of a pull request is asked of the person: GitHub's own `review-requested:@me`, which is a request to them or to a team they are in.
    ReviewRequested,
    /// The checks of one of the person's own pull requests fail: at least one of them has failed (a cancelled one has not).
    ChecksFailed,
}

impl PrEvent {
    /// Every event, in the order that a list of them is told in.
    pub const ALL: [PrEvent; 3] = [PrEvent::Opened, PrEvent::ReviewRequested, PrEvent::ChecksFailed];

    /// How `when` says it: `on github pr_opened`.
    pub fn word(self) -> &'static str {
        match self {
            PrEvent::Opened => "pr_opened",
            PrEvent::ReviewRequested => "review_requested",
            PrEvent::ChecksFailed => "checks_failed",
        }
    }

    /// The event that a word of `when` names, in any case.
    pub fn from_word(word: &str) -> Option<PrEvent> {
        PrEvent::ALL.into_iter().find(|event| event.word().eq_ignore_ascii_case(word))
    }

    /// What `gh pr list` is asked for it. Only the open pull requests matter to all three, and only the fields that the event reads are asked for.
    fn ask(self) -> Ask {
        match self {
            PrEvent::Opened => Ask { state: "open", fields: "number", narrow: &[] },
            PrEvent::ReviewRequested => Ask { state: "open", fields: "number", narrow: &["--search", "review-requested:@me"] },
            PrEvent::ChecksFailed => Ask { state: "open", fields: "number,headRefOid,statusCheckRollup", narrow: &["--author", "@me"] },
        }
    }
}

/// What `gh` said to the question of one event, as it was said: `Seen::learn` reads it.
pub struct Said {
    event: PrEvent,
    rows: Result<Vec<Row>, Error>,
}

/// What `gh` printed to the question of `event`, as a test of what holds the answers (`scheduler::github::Listening`) says it without a `gh`.
#[cfg(any(test, test_support))]
pub fn said_in_tests(event: PrEvent, printed: &str) -> Said {
    Said { event, rows: pr_list::read(printed) }
}

/// The questions of `events`, one `gh pr list` for each, asked through `run`.
fn ask_by(run: RunGh, events: &[PrEvent]) -> Vec<Said> {
    events.iter().map(|&event| Said { event, rows: pr_list::printed(event.ask(), run).and_then(|printed| pr_list::read(&printed)) }).collect()
}

/// The questions of `events`, asked of the `gh` of this computer in the project that `root` is in (any worktree of it). It may take as long as `gh` takes to answer, which is long when the network is bad: it is
/// not asked from a thread that something else waits for.
pub fn ask_here(root: &Path, events: &[PrEvent]) -> Vec<Said> {
    ask_by(&pr_list::here(root), events)
}

/// Why a question could not be asked or answered: a short name that stays the same while the cause does, and the words for a person.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LookTrouble {
    pub kind: &'static str,
    pub words: String,
}

impl LookTrouble {
    fn of(error: &Error) -> LookTrouble {
        let kind = match error {
            Error::GhMissing => "gh_missing",
            Error::GhNotSignedIn => "gh_signed_out",
            Error::NoGithubRemote => "no_github_remote",
            Error::NotARepo => "not_a_repo",
            Error::GhUnreachable { .. } | Error::Offline { .. } | Error::Timeout { .. } => "gh_unreachable",
            _ => "gh_failed",
        };
        LookTrouble { kind, words: error.to_string() }
    }
}

/// What a look found out for one event: the numbers of the pull requests that are news of it, the lowest first, or why it could not look.
#[derive(Debug, PartialEq, Eq)]
pub struct News {
    pub event: PrEvent,
    pub outcome: Result<Vec<u64>, LookTrouble>,
}

/// What is known of the pull requests of one project after the last look. Each event keeps its own, and nothing until it has been looked at once, which is what the first look is for.
#[derive(Default)]
pub struct Seen {
    /// The highest number among the open pull requests: a pull request with a higher one was opened since. A number is given once and goes up, so none that is opened later has a lower one.
    opened: Option<u64>,
    /// The pull requests that a review of the person was asked for.
    asked: Option<BTreeSet<u64>>,
    /// The pull requests whose checks were failing, each with the commit that they failed at: a new commit that fails is news, and so is a failure that was put right and came back.
    failing: Option<BTreeSet<(u64, String)>>,
}

impl Seen {
    /// Takes what `gh` said, keeps it as what is known, and says what is new in each answer. An answer that is a trouble is told as one and changes nothing that is known.
    pub fn learn(&mut self, said: Vec<Said>) -> Vec<News> {
        let mut told = Vec::new();
        for Said { event, rows } in said {
            told.push(News { event, outcome: rows.map(|rows| self.news(event, &rows)).map_err(|error| LookTrouble::of(&error)) });
        }
        told
    }

    /// Forgets what is known of the events that are not in `wanted`: when one of them is waited for again, it begins from what GitHub says then and not from what it said when it was last waited for.
    pub fn keep_only(&mut self, wanted: &[PrEvent]) {
        if !wanted.contains(&PrEvent::Opened) {
            self.opened = None;
        }
        if !wanted.contains(&PrEvent::ReviewRequested) {
            self.asked = None;
        }
        if !wanted.contains(&PrEvent::ChecksFailed) {
            self.failing = None;
        }
    }

    /// What is new in the rows of one event, which become what is known. Nothing is new in the first look.
    fn news(&mut self, event: PrEvent, rows: &[Row]) -> Vec<u64> {
        match event {
            PrEvent::Opened => {
                let open = numbers(rows);
                let news: Vec<u64> = match self.opened {
                    Some(high) => open.iter().copied().filter(|number| *number > high).collect(),
                    None => Vec::new(),
                };
                self.opened = Some(self.opened.unwrap_or(0).max(open.last().copied().unwrap_or(0)));
                news
            }
            PrEvent::ReviewRequested => fresh(&mut self.asked, numbers(rows)),
            PrEvent::ChecksFailed => {
                let failing: BTreeSet<(u64, String)> =
                    rows.iter().filter(|row| row.number != 0 && has_failed(row)).map(|row| (row.number, row.head_ref_oid.as_deref().unwrap_or("").trim().to_string())).collect();
                let mut news: Vec<u64> = fresh(&mut self.failing, failing).into_iter().map(|(number, _)| number).collect();
                news.dedup();
                news
            }
        }
    }
}

/// The numbers of the pull requests that the rows are of, the lowest first. A row with no number, which `gh` does not print, is not one.
fn numbers(rows: &[Row]) -> BTreeSet<u64> {
    rows.iter().map(|row| row.number).filter(|number| *number != 0).collect()
}

/// Whether one of the checks of the pull request has failed, by the same reading of them as the card of the pull request has.
fn has_failed(row: &Row) -> bool {
    checks_of(row.status_check_rollup.as_deref().unwrap_or(&[])).items.iter().any(|check| check.state == CheckState::Failed)
}

/// What is in `now` and was not in what was known (nothing, when nothing was), and `now` as what is known from here on.
fn fresh<T: Ord + Clone>(known: &mut Option<BTreeSet<T>>, now: BTreeSet<T>) -> Vec<T> {
    let news: Vec<T> = known.as_ref().map(|before| now.difference(before).cloned().collect()).unwrap_or_default();
    *known = Some(now);
    news
}

#[cfg(test)]
mod tests;
