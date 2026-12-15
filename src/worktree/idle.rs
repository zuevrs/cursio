//! Cleaning away the Worktree of a Task that nobody has used for some days, merged or not (b1554: a rule of clean-up for each project, as Orca's are; the setting is
//! `worktree_idle_days`, OFF at `0`, and a project's own table may say another number over the general one, `config::project`). It is the second rule of the window's half-hourly look
//! (`workspace/auto_clean.rs`), after the one for merged Tasks (`clean.rs`) and before the caps (`cap.rs`).
//!
//! A Worktree is USED when a commit, a checkout or a reset is made in it (`cap::touched`, which reads git's own log of its HEAD), so a Task that nobody has worked in for the days that
//! were set is idle. What goes is only what Archive Task takes without asking, by the same functions and in its plain mode (`Mode::Remove`, never `Force`): nothing with files that are
//! not committed, with commits that no remote has, whose changes could not be read, or that is locked. Nobody is looking when this runs, so it is stricter in one thing: a Worktree that a
//! tab of the window is open in stays. The branch stays with its commits (git's own rule of Archive: it goes only when it is merged), so what is taken is the folder and the room it
//! takes, and the Task can be made again from its branch.
//!
//! What stays says why, ONCE for the same reason (`History::told_idle`), and what was cleaned is told in one line and written to the history file with the reason.
//!
//! The clock is an argument, as it is for `clean` and `cap`: the functions here read none of their own.

use super::clean::{self, DAY};
use super::{Mode, Origin, State, archive, list};
use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

/// What a pass is asked: the time it is, the folders that a pane of the window is in, and what the person gave to run in a Worktree just before it goes. The days are each
/// project's own, and are given with the projects (`pass`).
#[derive(Clone, Debug)]
pub struct Ask {
    /// Unix seconds, from the window's clock.
    pub now: i64,
    /// The folders that the panes of the window have as their working folder: a Worktree that one is in (or in a folder of) stays.
    pub open: Vec<PathBuf>,
    /// What the person gave to run in a Worktree just before it goes (`worktree_removed_command`), run as Archive Task runs it.
    pub removed_command: Option<String>,
}

/// Why an idle Worktree stays.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Why {
    /// It is locked (`git worktree lock`): somebody wanted it kept.
    Locked,
    /// A tab of the window is open in it.
    Open,
    /// Files in it are not committed: how many.
    Changed(usize),
    /// Commits of its branch that no remote has: how many. They are on the branch, which stays, but Archive Task does not take such a folder without asking.
    OnlyHere(usize),
    /// Git could not say what is not committed in it: nothing is taken away on a guess.
    Unread,
    /// Git could not be asked about it, in the words of what went wrong: they are git's and Archive's own and are told as they are.
    Git(String),
    /// The look was clean and the removal went on, but git would not take it away: git's words, after the sentence that says it was git.
    Refused(String),
    /// Files in it that git ignores and that a person may miss (a setting, a key, a database): how many. Archive Task asks about them, and nobody is here to be asked.
    Ignored(usize),
}

impl Why {
    /// A short word for the history file: what a person was told once is told by it.
    pub fn key(&self) -> &'static str {
        match self {
            Why::Locked => "locked",
            Why::Open => "open",
            Why::Changed(_) => "changed",
            Why::OnlyHere(_) => "only-here",
            Why::Unread => "unread",
            // One word for both: a person who was told that git did not take a folder away is not told again because the words were another's.
            Why::Git(_) | Why::Refused(_) => "git",
            Why::Ignored(_) => "ignored",
        }
    }

    /// What it is, in plain words that follow `stays:`.
    pub fn says(&self) -> String {
        match self {
            Why::Locked => tr!("it is locked").to_string(),
            Why::Open => tr!("a tab is open in it").to_string(),
            Why::Changed(count) => tr_n!(*count, "{n} file in it is not committed", "{n} files in it are not committed"),
            Why::OnlyHere(count) => tr_n!(*count, "{n} commit of it is on no remote", "{n} commits of it are on no remote"),
            Why::Unread => tr!(super::UNREAD).to_string(),
            Why::Git(words) => words.clone(),
            Why::Refused(words) => tr_f!("git would not take it away: {words}", words = words),
            Why::Ignored(count) => clean::Why::Ignored(*count).said(),
        }
    }

    /// The same words in English whatever the window speaks: what the history file holds is written for a person who reads the file and for the tools that search it, and it
    /// does not change with the language of the window that happened to run the pass (as `clean::days_said` is for the days).
    pub fn says_in_english(&self) -> String {
        // The words that the merged Tasks' pass (`clean.rs`) says in English already are not written twice.
        match self {
            Why::Locked => clean::Why::Locked.says(),
            Why::Open => clean::Why::Open.says(),
            Why::Changed(count) => clean::Why::Changed(*count).says(),
            Why::OnlyHere(1) => "1 commit of it is on no remote".to_string(),
            Why::OnlyHere(count) => format!("{count} commits of it are on no remote"),
            Why::Unread => clean::Why::Unread.says(),
            Why::Git(words) => words.clone(),
            Why::Refused(words) => clean::Why::Git(words.clone()).says(),
            Why::Ignored(count) => clean::Why::Ignored(*count).says(),
        }
    }
}

/// What a pass found for one idle Worktree.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum What {
    /// The Worktree is gone. The branch is kept with its commits, unless git found it merged and took it too.
    Cleaned { branch_kept: bool },
    /// It stays.
    Stays(Why),
}

/// One idle Worktree of a pass.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Outcome {
    pub project: PathBuf,
    pub folder: PathBuf,
    pub name: String,
    pub branch: String,
    /// How many whole days ago the Worktree was last used.
    pub days_idle: i64,
    pub what: What,
}

/// What to do with one idle Worktree, from what was looked at: take it away, or leave it and say why.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Verdict {
    Clean,
    Stays(Why),
}

/// Whether a Worktree last used at `touched` has lain unused for `days` at `now`: the days are counted from the last use, and it is due at the very moment they are over. No days is
/// no rule, and a Worktree that cannot be placed in time (`None`) is never due: what cannot be placed in time is not the first to go.
pub fn due(now: i64, touched: Option<i64>, days: u32) -> bool {
    days > 0 && touched.is_some_and(|at| now.saturating_sub(at) >= i64::from(days).saturating_mul(DAY))
}

/// The whole of the rule for a Worktree that is due, from facts (no git, no clock): `state` is how Archive Task sees it, `open` whether a tab is in it. The order is that of the
/// questions that cost least, and it is Archive's own `State::at_risk` that decides the rest.
pub fn verdict(locked: bool, open: bool, state: &State) -> Verdict {
    if locked {
        return Verdict::Stays(Why::Locked);
    }
    if open {
        return Verdict::Stays(Why::Open);
    }
    // A status that was not read says no files, which is not none.
    if state.unread {
        return Verdict::Stays(Why::Unread);
    }
    if state.changed > 0 {
        return Verdict::Stays(Why::Changed(state.changed));
    }
    if state.alone > 0 && !state.adopted {
        return Verdict::Stays(Why::OnlyHere(state.alone));
    }
    Verdict::Clean
}

/// What a pass did, project by project.
#[derive(Debug, Default, PartialEq, Eq)]
pub struct Report {
    pub outcomes: Vec<Outcome>,
    /// Projects that git could not be asked about, with why: the next pass asks again, and nothing is told for them.
    pub trouble: Vec<(PathBuf, String)>,
}

/// One pass over `projects`, each with its own days (`0` leaves a project alone): the Worktrees of its Tasks that lie unused for its days are looked at, and the safe ones are cleaned
/// away; what stays is told with its reason. A Worktree that is not yet due, or was not made by Cursio, is left out of the answer.
pub fn pass(projects: &[(PathBuf, u32)], ask: &Ask) -> Report {
    let mut report = Report::default();
    for (project, days) in projects.iter().filter(|(project, days)| *days > 0 && clean::has_worktrees(project)) {
        match idle_in(project, *days, ask) {
            Ok(mut found) => report.outcomes.append(&mut found),
            Err(why) => report.trouble.push((project.clone(), why)),
        }
    }
    report
}

fn idle_in(project: &Path, days: u32, ask: &Ask) -> Result<Vec<Outcome>, String> {
    let mut found = Vec::new();
    for entry in list(project)?.iter().filter(|entry| entry.origin == Origin::Task && !entry.prunable && entry.path.is_dir()) {
        let touched = super::cap::touched(entry);
        if !due(ask.now, touched, days) {
            continue;
        }
        let outcome = |what| Outcome {
            project: project.to_path_buf(),
            folder: entry.path.clone(),
            name: entry.name.clone(),
            branch: entry.branch.clone().unwrap_or_default(),
            days_idle: ask.now.saturating_sub(touched.unwrap_or(ask.now)).max(0) / DAY,
            what,
        };
        let open = clean::open_in(&entry.path, &ask.open);
        // A Worktree that is locked or has a tab in it stays whatever git would say, so git is not asked.
        let state = if entry.locked || open {
            State::default()
        } else {
            match archive(project, &entry.path, Mode::Check) {
                Ok(looked) => looked.state,
                Err(why) if clean::gone(&why) => continue,
                Err(why) => {
                    found.push(outcome(What::Stays(Why::Git(why))));
                    continue;
                }
            }
        };
        match verdict(entry.locked, open, &state) {
            Verdict::Stays(why) => found.push(outcome(What::Stays(why))),
            Verdict::Clean => {
                let taken = clean::remove(project, entry, Mode::Remove, ask.removed_command.as_deref());
                found.extend(taken.map(|what| {
                    outcome(match what {
                        clean::What::Cleaned { branch_kept } => What::Cleaned { branch_kept },
                        clean::What::Stays(why) => What::Stays(from_clean(why)),
                    })
                }));
            }
        }
    }
    Ok(found)
}

/// What the removal of `clean` found, as this pass tells it: the reasons that both passes have are the same reasons, so that each is said in the window's words (a reason put
/// into `Why::Git` as English words would stand, English, in the middle of a Russian line). Only git's refusal keeps git's own words, after a sentence of ours.
pub(super) fn from_clean(why: clean::Why) -> Why {
    match why {
        clean::Why::Unread => Why::Unread,
        clean::Why::Locked => Why::Locked,
        clean::Why::Open => Why::Open,
        clean::Why::Changed(count) => Why::Changed(count),
        clean::Why::Ignored(count) => Why::Ignored(count),
        clean::Why::Git(words) => Why::Refused(words),
        // The look of a merged Task's pull request: `remove` says it only for a Task whose pull request was merged (`Mode::Merged`), and this pass removes with `Mode::Remove`.
        after_the_merge @ clean::Why::AfterTheMerge(_) => Why::Git(after_the_merge.says()),
    }
}

/// What the Worktrees that are told for the first time are told as: the outcomes that the person has not been told of (a Worktree that stays and was told already, for the same
/// reason, is not said again), in the order of the pass.
pub fn new_to_tell(outcomes: &[Outcome], told: &BTreeSet<(PathBuf, String)>) -> Vec<Outcome> {
    outcomes
        .iter()
        .filter(|outcome| match &outcome.what {
            What::Cleaned { .. } => true,
            What::Stays(why) => !told.contains(&(outcome.folder.clone(), why.key().to_string())),
        })
        .cloned()
        .collect()
}

/// How long a Worktree had lain unused, in the words of a count of days.
fn unused_for(days: i64) -> String {
    tr_n!(days.max(0), "{n} day", "{n} days")
}

/// What is said of the branches of what was cleaned: kept, except where git found one merged and took it with its Worktree.
fn branches_said(cleaned: &[&Outcome]) -> String {
    match cleaned {
        [one] if matches!(one.what, What::Cleaned { branch_kept: true }) => tr!("The branch is kept.").to_string(),
        [one] => tr_f!("The branch {branch} went with it, as git found it merged.", branch = one.branch),
        several if several.iter().all(|one| matches!(one.what, What::Cleaned { branch_kept: true })) => tr!("The branches are kept.").to_string(),
        _ => tr!("A branch that git found merged went with its Worktree, and the others are kept.").to_string(),
    }
}

/// The ONE line at the foot of the window that tells what was done, from the outcomes that are new to tell: what was cleaned and what stays.
pub fn line_for(told: &[Outcome]) -> Option<String> {
    let cleaned: Vec<&Outcome> = told.iter().filter(|outcome| matches!(outcome.what, What::Cleaned { .. })).collect();
    let stays: Vec<&Outcome> = told.iter().filter(|outcome| matches!(outcome.what, What::Stays(_))).collect();
    let mut parts = Vec::new();
    match cleaned.as_slice() {
        [] => {}
        [one] => parts.push(tr_f!(
            "Cleaned the Worktree of {name}: nobody had used it for {days}. {branches}",
            name = one.name,
            days = unused_for(one.days_idle),
            branches = branches_said(&cleaned)
        )),
        several => {
            let names: Vec<&str> = several.iter().map(|outcome| outcome.name.as_str()).collect();
            parts.push(tr_f!("Cleaned {count} idle Worktrees of Tasks: {names}. {branches}", count = several.len(), names = names.join(", "), branches = branches_said(&cleaned)));
        }
    }
    match stays.as_slice() {
        [] => {}
        [one] => {
            if let What::Stays(why) = &one.what {
                parts.push(tr_f!("The idle Worktree of {name} stays: {why}.", name = one.name, why = why.says()));
            }
        }
        several => {
            let names: Vec<&str> = several.iter().map(|outcome| outcome.name.as_str()).collect();
            parts.push(tr_f!("{count} idle Worktrees stay, as something in them would be lost: {names}.", count = several.len(), names = names.join(", ")));
        }
    }
    (!parts.is_empty()).then(|| parts.join(" "))
}

/// The words of one Worktree that was cleaned or stays, as the history file says them.
pub fn words_of(outcome: &Outcome) -> String {
    let days = clean::days_said(u32::try_from(outcome.days_idle.max(0)).unwrap_or(u32::MAX));
    match &outcome.what {
        What::Cleaned { branch_kept: true } => {
            format!("The Worktree of {} was cleaned away: nobody had used it for {days}. The branch {} is kept with its commits.", outcome.name, outcome.branch)
        }
        What::Cleaned { branch_kept: false } => {
            format!("The Worktree of {} was cleaned away: nobody had used it for {days}, and its branch {} was merged, so it is gone with it.", outcome.name, outcome.branch)
        }
        What::Stays(why) => format!("The idle Worktree of {} stays: {}. Nobody has used it for {days}.", outcome.name, why.says_in_english()),
    }
}

#[cfg(test)]
#[path = "idle_tests.rs"]
mod tests;
