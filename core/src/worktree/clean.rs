//! Cleaning away the Worktree of a Task whose pull request was merged, some days after the merge (b872, the owner's way A of `research_choices`: a
//! setting, OFF; `worktree_clean_days`). It cleans ONLY what Archive Task calls safe, by the same functions: `archive` looks at how the Task stands
//! and refuses what would lose work (files that are not committed, a lock), and a squash merge's commits that "only this folder has" are no loss
//! because the branch is kept with them (`workspace::tasks::sheet::archive_risky`, which goes by the same GitHub word that is used here).
//!
//! Nobody is looking when this runs, so it is stricter than Archive in two things and never looser: a Task with a commit that the merged pull request
//! did not take (work done after the merge, or a name that was used again) stays, and so does one that a tab of the window is open in. What the question of Archive Task
//! warns of before it takes a folder, a file that git ignores and that a person may miss, stays too: `remove` is the one door of this pass, the idle pass and the caps, and
//! there is nobody to say yes. Anything that stays says why, once (`History::told`), and what was cleaned is told in one line and written to the history file, with the reason.
//!
//! The clock is an argument: `Ask::now` is handed in by the window (`sessions::wall_now`, which a scripted run holds still, and the window does not
//! ask in a script at all), so a test says what time it is. The functions here read no clock of their own.

use super::{Entry, Mode, Origin, State, archive, archive_with, list};
use crate::gitops::{Merged, merged_of, merged_pulls};
use serde::{Deserialize, Serialize};
use std::collections::BTreeSet;
use std::io::Write as _;
use std::path::{Path, PathBuf};

/// A day, in seconds.
pub const DAY: i64 = 86_400;

/// A count of days that a person set, in words: `1 day`, `7 days` (never `1 days`). It is the setting's own number, not a time that went by.
pub fn days_said(days: u32) -> String {
    let unit = if days == 1 { "day" } else { "days" };
    format!("{days} {unit}")
}

/// The same count of days as `days_said`, in the language of the window: a counted noun, so that a language with more than two forms says it right. `days_said`
/// stays English for the words that go into the history file.
pub fn days_set(days: u32) -> String {
    tr_n!(days, "{n} day", "{n} days")
}

/// The name of the history file in Cursio's data folder.
pub const FILE: &str = "worktree-clean.jsonl";

/// How many lines of the history are kept when it is rewritten smaller, which is when it has twice as many.
const KEEP_LINES: usize = 500;

/// What a pass is asked: the time it is, how many days a merged Task waits, and the folders that a pane of the window is in.
#[derive(Clone, Debug)]
pub struct Ask {
    /// Unix seconds, from the window's clock.
    pub now: i64,
    /// Days after the merge (`worktree_clean_days`, 1 or more).
    pub days: u32,
    /// The folders that the panes of the window have as their working folder: a Worktree that one is in (or in a folder of) stays.
    pub open: Vec<PathBuf>,
    /// What the person gave to run in a Worktree just before it goes (`worktree_removed_command`): run as Archive Task runs it, in the folder of each Task that is cleaned away.
    pub removed_command: Option<String>,
}

/// Why a Worktree stays.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Why {
    /// It is locked (`git worktree lock`): somebody wanted it kept.
    Locked,
    /// Files in it are not committed: how many.
    Changed(usize),
    /// Commits of its branch that the merged pull request did not take (how many), or `None` when the commit that was merged is not here to
    /// compare with.
    AfterTheMerge(Option<usize>),
    /// A tab of the window is open in it.
    Open,
    /// Git would not take it away, in git's words.
    Git(String),
    /// Git could not say what is not committed in it (it did not answer, refused the folder or found its index broken): nothing is taken away on a guess.
    Unread,
    /// Files in it that git ignores and that a person may miss (a setting, a key, a database, anything that no build makes again): how many. They are in no commit, so they go with
    /// the folder, and Archive Task asks about them before it takes one (`ignored::Ignored::matters`); nobody is here to be asked.
    Ignored(usize),
}

impl Why {
    /// A short word for the file: `locked`, `changed`, `after-the-merge`, `open`, `git`, `unread`, `ignored`. What a person was told once is told by it.
    pub fn key(&self) -> &'static str {
        match self {
            Why::Locked => "locked",
            Why::Changed(_) => "changed",
            Why::AfterTheMerge(_) => "after-the-merge",
            Why::Open => "open",
            Why::Git(_) => "git",
            Why::Unread => "unread",
            Why::Ignored(_) => "ignored",
        }
    }

    /// What it is, in plain words that follow `stays:`.
    pub fn says(&self) -> String {
        match self {
            Why::Locked => "it is locked".to_string(),
            Why::Changed(1) => "1 file in it is not committed".to_string(),
            Why::Changed(count) => format!("{count} files in it are not committed"),
            Why::AfterTheMerge(Some(1)) => "1 commit of it came after the merge".to_string(),
            Why::AfterTheMerge(Some(count)) => format!("{count} commits of it came after the merge"),
            Why::AfterTheMerge(None) => "its commits could not be compared with the merged pull request".to_string(),
            Why::Open => "a tab is open in it".to_string(),
            Why::Git(words) => format!("git would not take it away: {words}"),
            // English as the words beside it are: this is the line of the history file, which is English whole.
            Why::Unread => super::UNREAD.to_string(),
            Why::Ignored(1) => "1 file that git ignores is in it, and you may miss it".to_string(),
            Why::Ignored(count) => format!("{count} files that git ignores are in it, and you may miss them"),
        }
    }

    /// `says` in the words of the window, for the line at the foot of the window (`says` stays English for the history file): a counted noun, so that a language with more than two forms says it right.
    pub(super) fn said(&self) -> String {
        match self {
            Why::Locked => tr!("it is locked").to_string(),
            Why::Changed(count) => tr_n!(*count, "{n} file in it is not committed", "{n} files in it are not committed"),
            Why::AfterTheMerge(Some(count)) => tr_n!(*count, "{n} commit of it came after the merge", "{n} commits of it came after the merge"),
            Why::AfterTheMerge(None) => tr!("its commits could not be compared with the merged pull request").to_string(),
            Why::Open => tr!("a tab is open in it").to_string(),
            Why::Git(words) => tr_f!("git would not take it away: {words}", words = words),
            Why::Unread => tr!(super::UNREAD).to_string(),
            Why::Ignored(count) => tr_n!(
                *count,
                "{n} file that git ignores is in it, and you may miss it",
                "{n} files that git ignores are in it, and you may miss them"
            ),
        }
    }
}

/// What a pass found for one Task.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum What {
    /// The Worktree is gone. The branch is kept with its commits, unless git found it merged and took it too.
    Cleaned { branch_kept: bool },
    /// It stays.
    Stays(Why),
}

/// One Task of a pass, with its pull request.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Outcome {
    pub project: PathBuf,
    pub folder: PathBuf,
    pub name: String,
    pub branch: String,
    pub number: u64,
    /// How many whole days ago the pull request was merged.
    pub days_ago: i64,
    pub what: What,
}

/// What to do with one merged Task, from what was looked at: nothing yet (the days are not over), clean it, or leave it and say why.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Verdict {
    /// The days are not over: nothing is looked at and nothing is said. How many seconds are left.
    Waiting { left: i64 },
    /// Clean it with this mode of Archive: `Remove` where git itself has no commit that no remote has, `Merged` where the pull request that
    /// GitHub merged is why those are no loss (the branch keeps them) and nothing is uncommitted (which is looked at again at the removal, and git is asked without `--force`).
    Clean(Mode),
    Stays(Why),
}

/// Whether `merged` is old enough for `days`: the days are counted from the merge, and a Task is due at the very moment they are over.
pub fn due(now: i64, merged_at: i64, days: u32) -> bool {
    now >= merged_at.saturating_add(i64::from(days) * DAY)
}

/// The whole of the rule, from facts (no git, no clock): `state` is how Archive Task sees the Task, `after_merge` how many commits its branch has
/// that the merged pull request's last commit has not (`None`: that commit is not here), `open` whether a tab is in it.
pub fn verdict(now: i64, days: u32, merged_at: i64, state: &State, locked: bool, after_merge: Option<usize>, open: bool) -> Verdict {
    if !due(now, merged_at, days) {
        return Verdict::Waiting { left: merged_at.saturating_add(i64::from(days) * DAY).saturating_sub(now) };
    }
    if locked {
        return Verdict::Stays(Why::Locked);
    }
    if open {
        return Verdict::Stays(Why::Open);
    }
    if state.changed > 0 {
        return Verdict::Stays(Why::Changed(state.changed));
    }
    // A status that was not read says no files, which is not none: nothing is taken away on it, and a merged pull request does not change that.
    if state.unread {
        return Verdict::Stays(Why::Unread);
    }
    match after_merge {
        Some(0) => {}
        other => return Verdict::Stays(Why::AfterTheMerge(other)),
    }
    // Everything on the branch is what the pull request took. Commits that no remote has are then the branch that GitHub deleted (and that git
    // forgot), which Archive Task passes for a merged pull request too: `Merged` is how it lets the folder go, with `changed` looked at again and git not forced (b4546).
    Verdict::Clean(if state.alone > 0 { Mode::Merged } else { Mode::Remove })
}

/// The commits that `branch` has and the pull request's last commit `sha` has not; `None` when git cannot say (the commit is not in this
/// repository, or `sha` is not a commit name at all: it is only ever used as hexadecimal digits, never as an option).
fn after_the_merge(project: &Path, branch: &str, sha: &str) -> Option<usize> {
    if sha.len() < 7 || !sha.chars().all(|letter| letter.is_ascii_hexdigit()) {
        return None;
    }
    super::ask(project, &["rev-list", "--count", &format!("{sha}..refs/heads/{branch}")]).ok()?.trim().parse().ok()
}

/// Whether a pane of the window is in `folder` or in a folder of it (both read through the links of the disk, as `/var` is `/private/var`). A pane's folder that is gone
/// stays as its shell spelled it, and the spellings that Windows reads alike are one place (`os_fs::is_within`).
pub(super) fn open_in(folder: &Path, open: &[PathBuf]) -> bool {
    let folder = crate::os_fs::canonical(folder).unwrap_or_else(|_| folder.to_path_buf());
    open.iter().any(|at| crate::os_fs::is_within(&crate::os_fs::canonical(at).unwrap_or_else(|_| at.clone()), &folder))
}

/// The Tasks of `project` that GitHub merged (`merged`) and whose days are over are looked at, and the safe ones are cleaned away; what stays is
/// told with its reason. A Task that is not yet due, or has no merged pull request, or was not made by Cursio, is left out of the answer.
pub fn clean_project(project: &Path, merged: &[Merged], ask: &Ask) -> Result<Vec<Outcome>, String> {
    let entries = list(project)?;
    let mut found = Vec::new();
    for entry in entries.iter().filter(|entry| entry.origin == Origin::Task && !entry.prunable && entry.path.is_dir()) {
        let Some(branch) = entry.branch.as_deref() else { continue };
        let Some(pull) = merged_of(merged, branch) else { continue };
        if !due(ask.now, pull.at, ask.days) {
            continue;
        }
        let outcome = |what| Outcome {
            project: project.to_path_buf(),
            folder: entry.path.clone(),
            name: entry.name.clone(),
            branch: branch.to_string(),
            number: pull.number,
            days_ago: (ask.now - pull.at).max(0) / DAY,
            what,
        };
        let state = match archive(project, &entry.path, Mode::Check) {
            Ok(looked) => looked.state,
            Err(why) if gone(&why) => continue,
            Err(why) => {
                found.push(outcome(What::Stays(Why::Git(why))));
                continue;
            }
        };
        let after = after_the_merge(project, branch, &pull.head_sha);
        match verdict(ask.now, ask.days, pull.at, &state, entry.locked, after, open_in(&entry.path, &ask.open)) {
            Verdict::Waiting { .. } => {}
            Verdict::Stays(why) => found.push(outcome(What::Stays(why))),
            Verdict::Clean(mode) => found.extend(remove(project, entry, mode, ask.removed_command.as_deref()).map(outcome)),
        }
    }
    Ok(found)
}

/// Whether `archive` says that the folder is no Worktree of the project any more: another window of this Mac took it away between the look and the
/// removal (each window looks by itself). There is nothing to tell of it.
pub(super) fn gone(why: &str) -> bool {
    super::is_no_task(why)
}

/// Why the Worktree of `entry` is not to be taken away by whoever cannot be asked: it holds files that git ignores and that a person may miss (a setting, a key, a database),
/// or what git ignores in it could not be looked at to the end. Git does not count those as changes, so `archive` alone would take them with the folder. None where nothing is in the way.
pub(super) fn ignored_keeps(entry: &Entry) -> Option<Why> {
    match super::ignored::look_for_loss(entry, super::size::Limits::default()) {
        Some(found) if found.matters() => Some(Why::Ignored(found.named.len() + found.other)),
        // The look ended before it had been through what a person could miss: that is no answer either.
        Some(found) if found.cut => Some(Why::Unread),
        Some(_) => None,
        None => Some(Why::Unread),
    }
}

/// The removal itself, which is Archive Task's: with `Merged` (the commits are the merged pull request's) what is not committed is looked at
/// AGAIN first, so that the words are the verdict's own; `archive_with` then keeps it on a look of its own and asks git without `--force`. `before` is what the person gave to run in the Worktree just before it goes (`worktree_removed_command`), which `archive_with` runs
/// as Archive Task does, after the last of its checks. `None` is a Worktree that was taken away meanwhile. The merged-Task pass, the idle pass and the caps all take a Worktree through
/// here, so the one look at what git ignores is here: a file that Archive Task would warn of stays, and so does a folder that could not be looked at, since nobody is here to say yes.
pub(super) fn remove(project: &Path, entry: &Entry, mode: Mode, before: Option<&str>) -> Option<What> {
    if let Some(why) = ignored_keeps(entry) {
        return Some(What::Stays(why));
    }
    if mode == Mode::Merged {
        match archive(project, &entry.path, Mode::Check) {
            // The same question as the first look, and a status that fails twice is not a clean folder twice.
            Ok(again) if again.state.unread => return Some(What::Stays(Why::Unread)),
            Ok(again) if again.state.changed == 0 => {}
            Ok(again) => return Some(What::Stays(Why::Changed(again.state.changed))),
            Err(why) if gone(&why) => return None,
            Err(why) => return Some(What::Stays(Why::Git(why))),
        }
    }
    match archive_with(project, &entry.path, mode, before) {
        Ok(done) if done.removed => Some(What::Cleaned { branch_kept: !done.branch_deleted }),
        // Archive looked by itself and could not read the status: that is not a thing that git said.
        Ok(done) if done.state.unread && !entry.locked => Some(What::Stays(Why::Unread)),
        Ok(done) => Some(What::Stays(Why::Git(done.kept.unwrap_or_else(|| "it was not taken away".to_string())))),
        Err(why) if gone(&why) => None,
        Err(why) => Some(What::Stays(Why::Git(why))),
    }
}

/// Whether `project` has linked worktrees at all, which is a look at a few folders and runs no program: a project that has none has no Task to clean. Git keeps the list in
/// `worktrees/` of its git folder, and `disk::git_project_of` finds a project in four shapes, so each is looked at: a clone (`.git` is that folder), a checkout whose `.git` is a file
/// that names it (a bare layout writes `gitdir: ./.bare`, and `git init --separate-git-dir` names a folder elsewhere), a `.bare` folder with its Worktrees beside it, and a bare
/// repository that is the project itself (its `HEAD` and its `worktrees` at the top). Looking only into `.git` left the passes of this folder, of `cap` and of `idle` blind to all but the first.
pub fn has_worktrees(project: &Path) -> bool {
    let listed = |git: &Path| std::fs::read_dir(git.join("worktrees")).is_ok_and(|mut folders| folders.next().is_some());
    let dot_git = project.join(".git");
    let named = crate::os_fs::read_note(&dot_git).and_then(|text| crate::facts::gitdir_of(&text, project));
    listed(&dot_git) || named.is_some_and(|git| listed(&git)) || listed(&project.join(".bare")) || (project.join("HEAD").is_file() && listed(project))
}

/// What a pass did, project by project.
#[derive(Debug, Default, PartialEq, Eq)]
pub struct Report {
    pub outcomes: Vec<Outcome>,
    /// Projects that GitHub or git could not be asked about, with why: the next pass asks again, and nothing is told for them.
    pub trouble: Vec<(PathBuf, String)>,
}

/// One pass over `projects`: those with linked worktrees are asked what GitHub merged (once for each), and `clean_project` does the rest.
pub fn pass(projects: &[PathBuf], ask: &Ask) -> Report {
    let mut report = Report::default();
    for project in projects.iter().filter(|project| has_worktrees(project)) {
        let merged = match merged_pulls(project) {
            Ok(merged) => merged,
            Err(why) => {
                report.trouble.push((project.clone(), why.to_string()));
                continue;
            }
        };
        match clean_project(project, &merged, ask) {
            Ok(mut found) => report.outcomes.append(&mut found),
            Err(why) => report.trouble.push((project.clone(), why)),
        }
    }
    report
}

// ---- what is told, and what is kept -----------------------------------------------

/// One line of the history file: what happened to a Task's Worktree and why. The names are whole words so that whoever opens the file knows it.
#[derive(Serialize, Deserialize)]
struct Line {
    at: i64,
    /// `cleaned` or `stays`.
    event: String,
    task: String,
    branch: String,
    folder: String,
    pull_request: u64,
    merged_days_ago: i64,
    /// For a Worktree that lay unused (`idle.rs`): how many whole days ago it was last used; left out of every other line.
    #[serde(default, skip_serializing_if = "is_zero")]
    idle_days: i64,
    /// For a Worktree that stays: the short word (`Why::key`), which is what is told once.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    why: String,
    /// What it says, in words.
    words: String,
}

fn is_zero(number: &i64) -> bool {
    *number == 0
}

/// How long ago the pull request was merged, in whole days.
fn when(days_ago: i64) -> String {
    match days_ago {
        0 => "today".to_string(),
        1 => "1 day ago".to_string(),
        days => format!("{days} days ago"),
    }
}

/// `when` in the words of the window (`when` stays English for the history file): a counted noun, so that a language with more than two forms says it right.
fn when_said(days_ago: i64) -> String {
    match days_ago {
        0 => tr!("today").to_string(),
        days => tr_n!(days, "{n} day ago", "{n} days ago"),
    }
}

/// The words of what happened, as the history file and the window's line say them.
pub fn words_of(outcome: &Outcome) -> String {
    let when = when(outcome.days_ago);
    match &outcome.what {
        What::Cleaned { branch_kept: true } => format!(
            "The Worktree of {} was cleaned away: its pull request #{} was merged {when}, and nothing in it was lost. The branch {} is kept with its commits.",
            outcome.name, outcome.number, outcome.branch
        ),
        What::Cleaned { branch_kept: false } => format!(
            "The Worktree of {} was cleaned away: its pull request #{} was merged {when}, and so was the branch {}, which is gone with it.",
            outcome.name, outcome.number, outcome.branch
        ),
        What::Stays(why) => format!("The Worktree of {} stays: {}. Its pull request #{} was merged {when}.", outcome.name, why.says(), outcome.number),
    }
}

/// What the history file holds: the file, and the line that is added.
pub struct History {
    file: PathBuf,
}

impl History {
    pub fn at(file: PathBuf) -> History {
        History { file }
    }

    /// The Worktrees that were told to stay already, each by its folder and the reason's word: said once, and said again only when the reason
    /// changes. A line that cannot be read is no line.
    pub fn told(&self) -> BTreeSet<(PathBuf, String)> {
        let text = std::fs::read_to_string(&self.file).unwrap_or_default();
        text.lines()
            .filter_map(|line| serde_json::from_str::<Line>(line).ok())
            .filter(|line| line.event == "stays" && !line.why.is_empty())
            .map(|line| (PathBuf::from(line.folder), line.why))
            .collect()
    }

    /// The idle Worktrees that were told to stay already (`idle.rs`), each by its folder and the reason's word: said once, and said again only when the reason changes.
    pub fn told_idle(&self) -> BTreeSet<(PathBuf, String)> {
        let text = std::fs::read_to_string(&self.file).unwrap_or_default();
        text.lines()
            .filter_map(|line| serde_json::from_str::<Line>(line).ok())
            .filter(|line| line.event == "idle-stays" && !line.why.is_empty())
            .map(|line| (PathBuf::from(line.folder), line.why))
            .collect()
    }

    /// Adds a line for each outcome, at `now`. The file is the person's alone (0600), and is cut back to its last lines when it has grown to twice
    /// what is kept (a rewrite, whole or not at all). A file that cannot be written is told by its error, and what was done stays done.
    pub fn record(&self, now: i64, outcomes: &[Outcome]) -> std::io::Result<()> {
        if outcomes.is_empty() {
            return Ok(());
        }
        let mut file = crate::atomic_file::append_private(&self.file)?;
        for outcome in outcomes {
            let (event, why) = match &outcome.what {
                What::Cleaned { .. } => ("cleaned", String::new()),
                What::Stays(why) => ("stays", why.key().to_string()),
            };
            let line = Line {
                at: now,
                event: event.to_string(),
                task: outcome.name.clone(),
                branch: outcome.branch.clone(),
                folder: outcome.folder.display().to_string(),
                pull_request: outcome.number,
                merged_days_ago: outcome.days_ago,
                idle_days: 0,
                why,
                words: words_of(outcome),
            };
            if let Ok(mut text) = serde_json::to_string(&line) {
                text.push('\n');
                file.write_all(text.as_bytes())?;
            }
        }
        drop(file);
        self.cut_back();
        Ok(())
    }

    /// Adds a line for each Worktree that a cap took away (`cap.rs`), to the same file and with the same cut-back: the event is `capped` and `why` is which cap (`count` or
    /// `size`). A Worktree is no pull request, so those two fields are left at none, and the words of each line are `cap::words_of`.
    pub fn record_capped(&self, now: i64, took: &[super::cap::Taken], caps: super::cap::Caps) -> std::io::Result<()> {
        if took.is_empty() {
            return Ok(());
        }
        let mut file = crate::atomic_file::append_private(&self.file)?;
        for one in took {
            let line = Line {
                at: now,
                event: "capped".to_string(),
                task: one.name.clone(),
                branch: one.branch.clone(),
                folder: one.folder.display().to_string(),
                pull_request: 0,
                merged_days_ago: 0,
                idle_days: 0,
                why: one.cap.key().to_string(),
                words: super::cap::words_of(one, caps),
            };
            if let Ok(mut text) = serde_json::to_string(&line) {
                text.push('\n');
                file.write_all(text.as_bytes())?;
            }
        }
        drop(file);
        self.cut_back();
        Ok(())
    }

    /// Adds a line for each idle Worktree that was cleaned or stays (`idle.rs`), to the same file and with the same cut-back: the event is `idle-cleaned` or `idle-stays`, and for one that
    /// stays `why` is the reason's word. A Worktree is no pull request, so those two fields are left at none.
    pub fn record_idle(&self, now: i64, outcomes: &[super::idle::Outcome]) -> std::io::Result<()> {
        if outcomes.is_empty() {
            return Ok(());
        }
        let mut file = crate::atomic_file::append_private(&self.file)?;
        for outcome in outcomes {
            let (event, why) = match &outcome.what {
                super::idle::What::Cleaned { .. } => ("idle-cleaned", String::new()),
                super::idle::What::Stays(why) => ("idle-stays", why.key().to_string()),
            };
            let line = Line {
                at: now,
                event: event.to_string(),
                task: outcome.name.clone(),
                branch: outcome.branch.clone(),
                folder: outcome.folder.display().to_string(),
                pull_request: 0,
                merged_days_ago: 0,
                idle_days: outcome.days_idle,
                why,
                words: super::idle::words_of(outcome),
            };
            if let Ok(mut text) = serde_json::to_string(&line) {
                text.push('\n');
                file.write_all(text.as_bytes())?;
            }
        }
        drop(file);
        self.cut_back();
        Ok(())
    }

    fn cut_back(&self) {
        let Ok(text) = std::fs::read_to_string(&self.file) else { return };
        let lines: Vec<&str> = text.lines().collect();
        if lines.len() <= KEEP_LINES * 2 {
            return;
        }
        let mut kept = lines[lines.len() - KEEP_LINES..].join("\n");
        kept.push('\n');
        let _ = crate::atomic_file::write(&self.file, kept.as_bytes(), crate::atomic_file::PRIVATE);
    }
}

/// What the Worktrees that are told for the first time are told as: the outcomes that the person has not been told of (a Worktree that stays and
/// was told already, for the same reason, is not said again), in the order of the pass.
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

/// The ONE line at the foot of the window that tells what was done, from the outcomes that are new to tell: what was cleaned and what stays.
pub fn line_for(told: &[Outcome]) -> Option<String> {
    let cleaned: Vec<&Outcome> = told.iter().filter(|outcome| matches!(outcome.what, What::Cleaned { .. })).collect();
    let stays: Vec<&Outcome> = told.iter().filter(|outcome| matches!(outcome.what, What::Stays(_))).collect();
    let mut parts = Vec::new();
    match cleaned.as_slice() {
        [] => {}
        [one] => {
            let branch = match one.what {
                What::Cleaned { branch_kept: false } => tr_f!("The branch {branch} went with it, as git found it merged.", branch = one.branch),
                _ => tr!("The branch is kept.").to_string(),
            };
            parts.push(tr_f!(
                "Cleaned the Worktree of {name}: its pull request #{number} was merged {when}. {branch}",
                name = one.name,
                number = one.number,
                when = when_said(one.days_ago),
                branch = branch
            ));
        }
        several => {
            let names: Vec<&str> = several.iter().map(|outcome| outcome.name.as_str()).collect();
            let branches = if several.iter().all(|outcome| matches!(outcome.what, What::Cleaned { branch_kept: true })) {
                tr!("The branches are kept.")
            } else {
                tr!("A branch that git found merged went with its Worktree, and the others are kept.")
            };
            parts.push(tr_f!("Cleaned {count} Worktrees of merged Tasks: {names}. {branches}", count = several.len(), names = names.join(", "), branches = branches));
        }
    }
    match stays.as_slice() {
        [] => {}
        [one] => {
            if let What::Stays(why) = &one.what {
                parts.push(tr_f!("The Worktree of {name} stays: {why}.", name = one.name, why = why.said()));
            }
        }
        several => {
            let names: Vec<&str> = several.iter().map(|outcome| outcome.name.as_str()).collect();
            parts.push(tr_f!("{count} merged Worktrees stay, as something in them would be lost: {names}.", count = several.len(), names = names.join(", ")));
        }
    }
    (!parts.is_empty()).then(|| parts.join(" "))
}

#[cfg(test)]
#[path = "clean_tests.rs"]
mod tests;

#[cfg(test)]
#[path = "foot_line_words_tests.rs"]
mod foot_line_words_tests;
