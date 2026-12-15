//! Caps on how many Worktrees of Tasks stay and how much room they take, with the clean-up that runs by itself (b3715; Cursor's `worktreeMaxCount` and
//! `worktreesGlobalMaxSizeGb`). Both are OFF unless the file says a number (`worktree_max_count` for each Project, `worktree_max_gb` for all the Worktrees of Tasks
//! together; `0` is no cap), because a delete that runs by itself is the person's word: nothing is taken away that nobody asked for.
//!
//! What goes is only what Archive Task takes without asking, by the same function and in its plain mode (`archive` with `Mode::Remove`, never `Force`): nothing with files
//! that are not committed, with commits that no remote has, whose changes could not be read, or that is locked. It is stricter in two things, as the clean-up of merged Tasks
//! is: a Worktree that a tab of the window is open in stays, and so does one that was used within the last day (`GRACE`), so that the Task that was just made is not the one
//! that goes when the older ones cannot. The one that was used longest ago goes first. The branch stays with its commits (git's own rule of Archive: it goes only when it
//! is merged), so what is taken is the folder and the room it takes.
//!
//! The clock is an argument, as it is for `clean`: the functions here read none of their own. The window that calls them is `workspace/auto_clean.rs`, at its half-hourly look.

use super::clean::{self, What};
use super::size::{self, Limits};
use super::{Entry, Mode, Origin, list};
use std::path::{Path, PathBuf};
use std::time::UNIX_EPOCH;

/// How long a Worktree that was used is spared by the caps, in seconds: a day.
pub const GRACE: i64 = clean::DAY;

/// How many bytes a gigabyte is, as `worktree_max_gb` counts it.
const GB: u64 = 1 << 30;

/// The caps. `0` is none.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Caps {
    /// The most Worktrees of Tasks that one Project keeps (`worktree_max_count`).
    pub count: u32,
    /// The most room that all the Worktrees of Tasks take together, in gigabytes (`worktree_max_gb`).
    pub gb: u32,
}

impl Caps {
    /// Whether any cap is set, which is whether a look has anything to do.
    pub fn any(self) -> bool {
        self.count > 0 || self.gb > 0
    }

    /// The room that all the Worktrees of Tasks may take together, in bytes.
    pub fn room(self) -> Option<u64> {
        (self.gb > 0).then(|| u64::from(self.gb).saturating_mul(GB))
    }
}

/// What a pass is asked: the time it is, the caps, and the folders that a pane of the window is in.
#[derive(Clone, Debug)]
pub struct Ask {
    /// Unix seconds, from the window's clock.
    pub now: i64,
    pub caps: Caps,
    /// The folders that the panes of the window have as their working folder: a Worktree that one is in (or in a folder of) stays.
    pub open: Vec<PathBuf>,
    /// What the person gave to run in a Worktree just before it goes (`worktree_removed_command`): run as Archive Task runs it, in the folder of each Worktree that a cap takes away.
    pub removed_command: Option<String>,
}

/// Which cap took a Worktree away.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Cap {
    /// The Project had more Worktrees of Tasks than `worktree_max_count`.
    Count,
    /// The Worktrees of Tasks took more room than `worktree_max_gb`.
    Size,
}

impl Cap {
    /// The short word for the history file.
    pub fn key(self) -> &'static str {
        match self {
            Cap::Count => "count",
            Cap::Size => "size",
        }
    }
}

/// A Worktree that a cap took away.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Taken {
    pub project: PathBuf,
    pub folder: PathBuf,
    pub name: String,
    pub branch: String,
    /// The branch is kept with its commits; it is not where git found it merged and took it too.
    pub branch_kept: bool,
    pub cap: Cap,
    /// What the Worktree took on the disk, where the cap on the room measured it.
    pub bytes: Option<u64>,
}

/// What a pass did.
#[derive(Debug, Default, PartialEq, Eq)]
pub struct Report {
    pub taken: Vec<Taken>,
    /// Projects that could not be looked at, with why: the next look asks again, and nothing is told for them.
    pub trouble: Vec<(PathBuf, String)>,
}

// ---- the rule, from facts -----------------------------------------------------------------------------------------------

/// How many of `have` Worktrees are more than `cap` allows (none where there is no cap).
pub fn over_count(have: usize, cap: u32) -> usize {
    if cap == 0 { 0 } else { have.saturating_sub(usize::try_from(cap).unwrap_or(usize::MAX)) }
}

/// How many bytes of `have` are more than `room` allows (none where there is no cap).
pub fn over_bytes(have: u64, room: Option<u64>) -> u64 {
    room.map_or(0, |room| have.saturating_sub(room))
}

/// Whether a Worktree is left alone for having been used lately: within `GRACE` of `now`, or at a time that could not be read (what cannot be placed in time is not the first to go).
pub fn spared(touched: Option<i64>, now: i64) -> bool {
    touched.is_none_or(|at| now.saturating_sub(at) < GRACE)
}

/// The order in which Worktrees are looked at, as places in `items` (when each was last used, and a name to tell the ones of one time apart): the one that was used longest ago first,
/// and none of those that are spared.
pub fn order_of<K: Ord>(items: &[(Option<i64>, K)], now: i64) -> Vec<usize> {
    let mut at: Vec<usize> = (0..items.len()).filter(|&place| !spared(items[place].0, now)).collect();
    at.sort_by(|&a, &b| items[a].0.cmp(&items[b].0).then_with(|| items[a].1.cmp(&items[b].1)));
    at
}

// ---- what is on the disk ------------------------------------------------------------------------------------------------

/// A Worktree of a Task, with when it was last used.
#[derive(Clone, Debug)]
struct Held {
    project: PathBuf,
    entry: Entry,
    touched: Option<i64>,
}

/// When a Worktree was last used, in Unix seconds, as git's own folder for it tells: the newest of its `HEAD` and the log of it, which a commit, a checkout and a reset write to.
/// `None` where neither can be read.
pub(super) fn touched(entry: &Entry) -> Option<i64> {
    let admin = super::git_dir_of(&entry.path)?;
    [admin.join("logs").join("HEAD"), admin.join("HEAD")]
        .iter()
        .filter_map(|file| std::fs::metadata(file).ok()?.modified().ok())
        .filter_map(|at| at.duration_since(UNIX_EPOCH).ok())
        .map(|since| i64::try_from(since.as_secs()).unwrap_or(i64::MAX))
        .max()
}

/// The Worktrees of Tasks of `project`: not the project itself, not somebody's own, not one that git lists and whose folder is gone.
fn held_in(project: &Path) -> Result<Vec<Held>, String> {
    Ok(list(project)?
        .into_iter()
        .filter(|entry| entry.origin == Origin::Task && !entry.prunable && entry.path.is_dir())
        .map(|entry| Held { project: project.to_path_buf(), touched: touched(&entry), entry })
        .collect())
}

/// The places in `held` in the order they are looked at.
fn order(held: &[Held], now: i64) -> Vec<usize> {
    let items: Vec<(Option<i64>, &Path)> = held.iter().map(|one| (one.touched, one.entry.path.as_path())).collect();
    order_of(&items, now)
}

/// Takes the Worktree away if Archive Task would without asking and no tab is open in it: whether the branch was kept, when it went; `None` when it stays (or went meanwhile).
fn take(held: &Held, ask: &Ask) -> Option<bool> {
    if held.entry.locked || clean::open_in(&held.entry.path, &ask.open) {
        return None;
    }
    match clean::remove(&held.project, &held.entry, Mode::Remove, ask.removed_command.as_deref())? {
        What::Cleaned { branch_kept } => Some(branch_kept),
        What::Stays(_) => None,
    }
}

fn taken(held: &Held, branch_kept: bool, cap: Cap, bytes: Option<u64>) -> Taken {
    Taken {
        project: held.project.clone(),
        folder: held.entry.path.clone(),
        name: held.entry.name.clone(),
        branch: held.entry.branch.clone().unwrap_or_default(),
        branch_kept,
        cap,
        bytes,
    }
}

/// One pass over `projects`: those with linked Worktrees are looked at. A Project with more Worktrees of Tasks than the cap of their number loses the ones that were used longest
/// ago until it is at the cap; then, where there is a cap on the room, what is left of all the Projects is measured and the same is done until it is under the cap. A Worktree that
/// stays (changes, commits that no remote has, locked, open in a tab, used lately) stays, and the cap is then not met: nothing is taken on a guess.
pub fn pass(projects: &[PathBuf], ask: &Ask) -> Report {
    run(projects, ask, ask.caps.room())
}

/// `pass` with the room that is allowed said in bytes, which is how a test says a room that is small.
pub(super) fn run(projects: &[PathBuf], ask: &Ask, room: Option<u64>) -> Report {
    let mut report = Report::default();
    let mut left: Vec<Held> = Vec::new();
    for project in projects.iter().filter(|project| clean::has_worktrees(project)) {
        let mut held = match held_in(project) {
            Ok(held) => held,
            Err(why) => {
                report.trouble.push((project.clone(), why));
                continue;
            }
        };
        let mut over = over_count(held.len(), ask.caps.count);
        let mut gone = vec![false; held.len()];
        for at in order(&held, ask.now) {
            if over == 0 {
                break;
            }
            if let Some(branch_kept) = take(&held[at], ask) {
                report.taken.push(taken(&held[at], branch_kept, Cap::Count, None));
                gone[at] = true;
                over -= 1;
            }
        }
        let mut place = 0;
        held.retain(|_| {
            place += 1;
            !gone[place - 1]
        });
        left.extend(held);
    }
    if room.is_some() {
        let sizes: Vec<u64> = left.iter().map(|one| size::measure(&one.entry.path, Limits::default()).worktree.bytes).collect();
        let mut over = over_bytes(sizes.iter().fold(0u64, |sum, bytes| sum.saturating_add(*bytes)), room);
        for at in order(&left, ask.now) {
            if over == 0 {
                break;
            }
            if let Some(branch_kept) = take(&left[at], ask) {
                report.taken.push(taken(&left[at], branch_kept, Cap::Size, Some(sizes[at])));
                over = over.saturating_sub(sizes[at]);
            }
        }
    }
    report
}

// ---- what is told -------------------------------------------------------------------------------------------------------

/// The name of the folder of a Project, as it is told.
fn project_name(project: &Path) -> String {
    project.file_name().map(|name| name.to_string_lossy().into_owned()).unwrap_or_default()
}

/// Why a Worktree was taken, in plain words that follow `:`.
fn why_said(one: &Taken, caps: Caps) -> String {
    match (one.cap, one.bytes) {
        (Cap::Count, _) => tr_f!("{project} keeps at most {count} Worktrees of Tasks", project = project_name(&one.project), count = caps.count),
        (Cap::Size, Some(bytes)) => tr_f!("the Worktrees of Tasks may take {gb} GB together, and it took {size}", gb = caps.gb, size = crate::figures::size_words(bytes)),
        (Cap::Size, None) => tr_f!("the Worktrees of Tasks may take {gb} GB together", gb = caps.gb),
    }
}

/// `why_said` in English whatever the window speaks, for the history file (it is a record for a person who reads the file and for the tools that search it, and the language of the window
/// that ran the pass is not its language).
fn why_said_in_english(one: &Taken, caps: Caps) -> String {
    match (one.cap, one.bytes) {
        (Cap::Count, _) => format!("{} keeps at most {} Worktrees of Tasks", project_name(&one.project), caps.count),
        (Cap::Size, Some(bytes)) => format!("the Worktrees of Tasks may take {} GB together, and it took {}", caps.gb, crate::figures::size_words_in_english(bytes)),
        (Cap::Size, None) => format!("the Worktrees of Tasks may take {} GB together", caps.gb),
    }
}

/// What is said of the branches of what was taken: kept, except where git found one merged and took it with its Worktree.
fn branches_said(taken: &[Taken]) -> String {
    match taken {
        [one] if one.branch_kept => tr!("The branch is kept.").to_string(),
        [one] => tr_f!("The branch {branch} went with it, as git found it merged.", branch = one.branch),
        several if several.iter().all(|one| one.branch_kept) => tr!("The branches are kept.").to_string(),
        _ => tr!("A branch that git found merged went with its Worktree, and the others are kept.").to_string(),
    }
}

/// The ONE line at the foot of the window that tells what a pass took away, and why; none when it took nothing.
pub fn line_for(taken: &[Taken], caps: Caps) -> Option<String> {
    match taken {
        [] => None,
        [one] => Some(tr_f!("Cleaned the Worktree of {name}: {why}. {branches}", name = one.name, why = why_said(one, caps), branches = branches_said(taken))),
        several => {
            let names: Vec<&str> = several.iter().map(|one| one.name.as_str()).collect();
            Some(tr_f!(
                "Cleaned {count} Worktrees of Tasks over the limit that you set: {names}. {branches}",
                count = several.len(),
                names = names.join(", "),
                branches = branches_said(several)
            ))
        }
    }
}

/// The words of one Worktree that was taken, as the history file says them.
pub fn words_of(one: &Taken, caps: Caps) -> String {
    let branch = if one.branch_kept {
        format!("The branch {} is kept with its commits.", one.branch)
    } else {
        format!("The branch {} was merged, and is gone with it.", one.branch)
    };
    format!("The Worktree of {} was cleaned away: {}. {branch}", one.name, why_said_in_english(one, caps))
}

#[cfg(test)]
#[path = "cap_tests.rs"]
mod tests;
