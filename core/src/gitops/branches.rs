//! `Clean up branches` (`cursio git branches --gone --merged`, and the sheet of the window): the local branches that are of no use any more,
//! and taking them away in one batch that ONE call brings back.
//!
//! A branch is offered when it is MERGED into the default branch (every commit of it is in `main`), or when its upstream is GONE (what it
//! followed was deleted on the remote, which is what a merged pull request leaves behind). Three kinds are never offered, and are named
//! instead (`LeftAlone`): the default branch, the branch the folder is on, and a branch that is checked out in a Worktree. Nothing of a
//! remote is touched, and nothing is deleted that git itself would keep: the deletion is `git branch -d`, whose check is git's own.
//!
//! Two more words about what is deleted and when:
//!
//! - A branch that is merged into the default branch but that `-d` still refuses (git checks against the branch it follows, or against the
//!   branch the folder is on, and neither need hold it) is deleted with `-D`: its commits are all in the default branch, so nothing is
//!   lost, and the tip is checked again just before.
//! - A branch whose upstream is gone and that is NOT in the default branch is what a squash merge leaves (git cannot see that it was
//!   merged). `-d` refuses it, and only a plain second confirmation (`force`) lets `-D` take it. Never without.
//!
//! Before a branch goes, its tip is written as `refs/cursio/undo/<time>/<name>`; one batch has one `<time>`, so `restore` brings the whole
//! batch back (the branch at its tip, not its setting of what it followed). The tips are kept for seven days and dropped after: every
//! delete and every restore looks at the old ones. All of it works on the commits that are there: no network, and a branch whose tip
//! moved since it was looked at is not the one that was offered.

use super::*;
use std::collections::{BTreeMap, HashMap, HashSet};

/// How long the tip of a deleted branch is kept to be brought back, in seconds: seven days.
pub const KEEP_SECS: i64 = 7 * 24 * 60 * 60;

/// Where the tips of deleted branches wait: `refs/cursio/undo/<time>/<name>`.
pub const UNDO: &str = "refs/cursio/undo";

/// What a call asks for is more than this many names at once: a window offers what is on its list, and a list of thousands is a mistake.
pub const MOST_NAMES: usize = 5_000;

/// A local branch that is of no use any more, and why it is offered.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Candidate {
    pub name: String,
    pub oid: Oid,
    /// The words of the commit at its tip, and when it was made (seconds since 1970).
    pub subject: String,
    pub time: i64,
    /// Every commit of it is in the default branch.
    pub merged: bool,
    /// What it followed is gone from the remote.
    pub gone: bool,
    /// What it followed, gone or not.
    pub upstream: Option<String>,
}

/// Why a branch that would have been offered is left alone.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Why {
    /// It is the default branch.
    Default,
    /// The folder is on it.
    Current,
    /// It is checked out in a Worktree (or in another folder of the same repository).
    Worktree,
}

/// A branch that is never deleted from here, and why.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct LeftAlone {
    pub name: String,
    pub why: Why,
    /// The folder it is checked out in, for a Worktree's; `null` for the others (the document has one key set, whatever the branch).
    #[serde(default)]
    pub path: Option<String>,
}

impl LeftAlone {
    /// What keeps it, without its name: `the default branch`, `this folder is on it`, `checked out in ../task`.
    pub fn because(&self) -> String {
        match self.why {
            Why::Default => "the default branch".to_string(),
            Why::Current => "this folder is on it".to_string(),
            Why::Worktree => match &self.path {
                Some(path) => format!("checked out in {path}"),
                None => "checked out in a worktree".to_string(),
            },
        }
    }

    /// `main (the default branch)`: the name and what keeps it.
    pub fn words(&self) -> String {
        format!("{} ({})", self.name, self.because())
    }
}

/// `left alone: main (the default branch), task (checked out in ../task)`, or none where nothing is left alone.
pub fn left_alone_line(left: &[LeftAlone]) -> Option<String> {
    (!left.is_empty()).then(|| format!("left alone: {}", left.iter().map(LeftAlone::words).collect::<Vec<_>>().join(", ")))
}

/// What can be cleaned up: the default branch (none when the project has none of the usual names), the branches that are offered, the
/// gone ones first and each kind the newest first, and the branches that would have been offered and are left alone.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Cleanup {
    pub default: Option<String>,
    pub candidates: Vec<Candidate>,
    pub left_alone: Vec<LeftAlone>,
}

impl Cleanup {
    /// The branches of a kind: those whose upstream is gone and those that are merged, or both, as a command line says it.
    pub fn of_kind(&self, gone: bool, merged: bool) -> Vec<&Candidate> {
        self.candidates.iter().filter(|branch| (gone && branch.gone) || (merged && branch.merged)).collect()
    }
}

/// One branch of the project, as git lists it.
struct Local {
    name: String,
    current: bool,
    upstream: Option<String>,
    gone: bool,
    oid: Oid,
    subject: String,
    time: i64,
}

/// The local branches, with what each follows and whether that is gone.
fn locals(root: &Path) -> Result<Vec<Local>, Error> {
    let format = "--format=%(HEAD)%1f%(refname)%1f%(upstream:short)%1f%(upstream:track,nobracket)%1f%(objectname)%1f%(committerdate:unix)%1f%(contents:subject)%1e";
    let ran = git_ok(root, &["for-each-ref", "--sort=-committerdate", format, "refs/heads"], QUICK, true, None)?;
    let mut found = Vec::new();
    // A record ends with the mark and a line break, which git writes after every one: a subject has no line break, so a mark in one ends nothing.
    for record in ran.out().split_inclusive("\x1e\n") {
        // The end of the record is the mark and the line break; a mark before it is the subject's own.
        let record = record.strip_suffix("\x1e\n").or_else(|| record.strip_suffix('\x1e')).unwrap_or(record);
        // The subject is a commit's words and may hold the mark that ends a field: it is all that is left of the record after the other six.
        let mut fields = record.trim_start_matches('\n').splitn(7, '\x1f');
        let (Some(head), Some(full), Some(upstream), Some(tracked), Some(oid), Some(time), Some(subject)) =
            (fields.next(), fields.next(), fields.next(), fields.next(), fields.next(), fields.next(), fields.next())
        else {
            continue;
        };
        let Some(name) = full.strip_prefix("refs/heads/") else { continue };
        found.push(Local {
            name: name.to_string(),
            current: head == "*",
            upstream: Some(upstream.to_string()).filter(|upstream| !upstream.is_empty()),
            gone: tracked.split(',').any(|part| part.trim() == "gone"),
            oid: oid.to_string(),
            subject: subject.to_string(),
            time: time.parse().unwrap_or(0),
        });
    }
    Ok(found)
}

/// The default branch of the project and the ref that "merged" is read against: the branch itself where the project has it, else what the
/// remote has of it.
struct Default {
    name: String,
    reference: String,
}

/// The default branch: the one the remote says (its `HEAD`), else `main`, else `master`; read from the project's own branch when it has
/// one, else from the remote's. The remote is `origin`, or the only one the project has, whatever it is called (`primary_remote`; `origin` still where the refs of one are there with no remote
/// set up). None where there is none of these.
fn default_branch(root: &Path, locals: &[Local]) -> Option<Default> {
    let remote = primary_remote(root).unwrap_or_else(|| "origin".to_string());
    let under = format!("refs/remotes/{remote}/");
    let mut names = Vec::new();
    if let Ok(ran) = git_ok(root, &["symbolic-ref", "--quiet", &format!("{under}HEAD")], QUICK, true, None)
        && let Some(name) = ran.out().trim().strip_prefix(under.as_str())
        && branch_name(name)
    {
        names.push(name.to_string());
    }
    for usual in ["main", "master"] {
        if !names.iter().any(|name| name == usual) {
            names.push(usual.to_string());
        }
    }
    for name in names {
        if locals.iter().any(|local| local.name == name) {
            return Some(Default { reference: format!("refs/heads/{name}"), name });
        }
        let reference = format!("{under}{name}");
        if git_ok(root, &["rev-parse", "--verify", "--quiet", &reference], QUICK, true, None).is_ok() {
            return Some(Default { name, reference });
        }
    }
    None
}

/// The local branches whose every commit is in `reference`.
fn merged_into(root: &Path, reference: &str) -> Result<HashSet<String>, Error> {
    let merged = format!("--merged={reference}");
    let ran = git_ok(root, &["for-each-ref", &merged, "--format=%(refname)", "refs/heads"], QUICK, true, None)?;
    Ok(ran.out().lines().filter_map(|line| line.trim().strip_prefix("refs/heads/")).map(str::to_string).collect())
}

/// The branches that are checked out in a folder of the repository (the main one and every Worktree), and the folder of each.
fn checked_out(root: &Path) -> Result<HashMap<String, String>, Error> {
    let ran = git_ok(root, &["worktree", "list", "--porcelain"], QUICK, true, None)?;
    let mut found = HashMap::new();
    let mut path = String::new();
    for line in ran.out().lines() {
        if let Some(folder) = line.strip_prefix("worktree ") {
            path = folder.to_string();
        } else if let Some(branch) = line.strip_prefix("branch refs/heads/") {
            found.entry(branch.to_string()).or_insert_with(|| path.clone());
        }
    }
    Ok(found)
}

/// What there is to clean up in the project at `root`.
pub fn cleanup(root: &Path) -> Result<Cleanup, Error> {
    let locals = locals(root)?;
    let default = default_branch(root, &locals);
    let merged = match &default {
        Some(default) => merged_into(root, &default.reference)?,
        None => HashSet::new(),
    };
    let out = checked_out(root)?;
    let mut found = Cleanup { default: default.as_ref().map(|default| default.name.clone()), ..Cleanup::default() };
    for local in locals {
        let is_merged = merged.contains(&local.name);
        if !is_merged && !local.gone {
            continue;
        }
        let alone = if default.as_ref().is_some_and(|default| default.name == local.name) {
            Some((Why::Default, None))
        } else if local.current {
            Some((Why::Current, None))
        } else {
            out.get(&local.name).map(|path| (Why::Worktree, Some(path.clone())))
        };
        if let Some((why, path)) = alone {
            found.left_alone.push(LeftAlone { name: local.name, why, path });
            continue;
        }
        found.candidates.push(Candidate {
            name: local.name,
            oid: local.oid,
            subject: local.subject,
            time: local.time,
            merged: is_merged,
            gone: local.gone,
            upstream: local.upstream,
        });
    }
    // Stable: the gone ones first, and in each kind the order of the dates that git gave (the newest first).
    found.candidates.sort_by_key(|branch| !branch.gone);
    Ok(found)
}

// ---- taking away ------------------------------------------------------------------

/// Which branches a call means: every one of a kind, and the ones that are named. A name is only taken when it is offered.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Selection {
    pub gone: bool,
    pub merged: bool,
    pub names: Vec<String>,
}

impl Selection {
    pub fn is_empty(&self) -> bool {
        !self.gone && !self.merged && self.names.is_empty()
    }
}

/// Why a branch that was asked for was not deleted.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Because {
    /// It is not on the list: it is not merged into the default branch and what it follows is not gone (or there is no such branch).
    NotOffered,
    /// It is the default branch, the one the folder is on, or one that a Worktree has.
    LeftAlone,
    /// What it follows is gone, git does not see it as merged, and the second confirmation was not given.
    NotMerged,
    /// Git said no, and the words are with it.
    Git,
}

/// A branch that was asked for and stays, and why.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Kept {
    pub name: String,
    pub because: Because,
    pub said: String,
}

/// What a clean-up did, or, as a dry run, what it would do.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Cleaned {
    /// Nothing was done: `would_delete` is what would be.
    pub dry_run: bool,
    /// What one `restore` brings back, as it was written: `null` where nothing was deleted.
    ///
    /// The lists below are said whether or not they have anything in them (`[]`): `cursio git branches delete --json` gave a document whose
    /// keys came and went with the repository, and a script that reads `.cleaned.kept` had to know which. A document of an older server
    /// that left them out is still read (`default`).
    #[serde(default)]
    pub batch: Option<String>,
    #[serde(default)]
    pub deleted: Vec<Candidate>,
    #[serde(default)]
    pub would_delete: Vec<Candidate>,
    #[serde(default)]
    pub kept: Vec<Kept>,
    #[serde(default)]
    pub left_alone: Vec<LeftAlone>,
}

impl Cleaned {
    /// The names that were taken away.
    #[cfg(any(test, test_support))]
    pub fn names(&self) -> Vec<&str> {
        let list = if self.dry_run { &self.would_delete } else { &self.deleted };
        list.iter().map(|branch| branch.name.as_str()).collect()
    }
}

/// The branches that `selection` means among those that are offered, and those that were named and are not (with why).
fn choose<'a>(found: &'a Cleanup, selection: &Selection) -> (Vec<&'a Candidate>, Vec<Kept>) {
    let mut chosen: Vec<&Candidate> = found.of_kind(selection.gone, selection.merged);
    let mut kept = Vec::new();
    for name in &selection.names {
        if chosen.iter().any(|branch| branch.name == *name) {
            continue;
        }
        if let Some(branch) = found.candidates.iter().find(|branch| branch.name == *name) {
            chosen.push(branch);
        } else if let Some(alone) = found.left_alone.iter().find(|alone| alone.name == *name) {
            kept.push(Kept { name: name.clone(), because: Because::LeftAlone, said: format!("it is never deleted from here: {}", alone.because()) });
        } else {
            let said = match &found.default {
                Some(default) => format!("it is not merged into {default} and what it follows is not gone"),
                None => "what it follows is not gone, and the project has no default branch to be merged into".to_string(),
            };
            kept.push(Kept { name: name.clone(), because: Because::NotOffered, said });
        }
    }
    (chosen, kept)
}

/// What a clean-up of `selection` would delete, and nothing is done: a dry run.
pub fn plan(root: &Path, selection: &Selection) -> Result<Cleaned, Error> {
    check_selection(selection)?;
    let found = cleanup(root)?;
    let (chosen, kept) = choose(&found, selection);
    Ok(Cleaned { dry_run: true, would_delete: chosen.into_iter().cloned().collect(), kept, left_alone: found.left_alone, ..Cleaned::default() })
}

fn check_selection(selection: &Selection) -> Result<(), Error> {
    if let Some(name) = selection.names.iter().find(|name| !branch_name(name)) {
        return Err(Error::BadName { name: crate::graphemes::head(name, 200).to_string() });
    }
    if selection.names.len() > MOST_NAMES {
        return Err(Error::Failed { code: None, output: format!("more than {MOST_NAMES} branches at once: take fewer") });
    }
    Ok(())
}

/// The ref that keeps the tip of a deleted branch.
fn undo_ref(batch: &str, name: &str) -> String {
    format!("{UNDO}/{batch}/{name}")
}

/// The first `<time>` from `now` on that no batch has: two clean-ups in one second are two batches.
fn free_batch(root: &Path, now: i64) -> Result<String, Error> {
    let mut at = now.max(0);
    loop {
        let prefix = format!("{UNDO}/{at}/");
        let ran = git_ok(root, &["for-each-ref", "--count=1", "--format=%(refname)", &prefix], QUICK, true, None)?;
        if ran.out().trim().is_empty() {
            return Ok(at.to_string());
        }
        at += 1;
    }
}

/// What the tip of a local branch is now, or none where there is no such branch.
fn tip_of(root: &Path, name: &str) -> Option<Oid> {
    let head = format!("refs/heads/{name}");
    git_ok(root, &["rev-parse", "--verify", "--quiet", &head], QUICK, true, None).ok().map(|ran| ran.out().trim().to_string())
}

/// Whether git said that a branch is not fully merged, which `-d` says before it does nothing.
fn not_fully_merged(said: &str) -> bool {
    said.to_lowercase().contains("not fully merged")
}

/// Takes `selection` away: each branch is written to the undo refs first, then `git branch -d`; see the top of this file for when `-D` is
/// used (`force` is the second confirmation for a gone branch that git does not see as merged). `now` is the time of the batch.
pub fn delete(root: &Path, selection: &Selection, force: bool, now: i64) -> Result<Cleaned, Error> {
    check_selection(selection)?;
    let found = cleanup(root)?;
    let (chosen, mut kept) = choose(&found, selection);
    let mut done = Cleaned { left_alone: found.left_alone.clone(), ..Cleaned::default() };
    if chosen.is_empty() {
        done.kept = kept;
        return Ok(done);
    }
    // What is old is let go first, so that the refs of a project do not only grow.
    let _ = prune(root, now);
    let batch = free_batch(root, now)?;
    for branch in chosen {
        // The tip is looked at again: a branch that moved since it was offered is not the one that was.
        if tip_of(root, &branch.name).as_deref() != Some(branch.oid.as_str()) {
            kept.push(Kept { name: branch.name.clone(), because: Because::NotOffered, said: "it has moved since it was looked at: look again".to_string() });
            continue;
        }
        let keep = undo_ref(&batch, &branch.name);
        if let Err(error) = git_ok(root, &["update-ref", &keep, &branch.oid, ""], WRITE, false, None) {
            kept.push(Kept { name: branch.name.clone(), because: Because::Git, said: format!("its tip could not be kept to bring it back, so it stays: {error}") });
            continue;
        }
        match take_away(root, branch, force) {
            Ok(()) => done.deleted.push(branch.clone()),
            Err((because, said)) => {
                // Nothing was deleted: the tip that was kept is not needed.
                let _ = git_ok(root, &["update-ref", "-d", &keep], WRITE, false, None);
                kept.push(Kept { name: branch.name.clone(), because, said });
            }
        }
    }
    done.batch = (!done.deleted.is_empty()).then_some(batch);
    done.kept = kept;
    Ok(done)
}

/// One branch: `-d`, and `-D` only where nothing is lost (the tip is in the default branch) or where the second confirmation was given.
fn take_away(root: &Path, branch: &Candidate, force: bool) -> Result<(), (Because, String)> {
    let ran = git(root, &["branch", "-d", "--", &branch.name], WRITE, false, None).map_err(|error| (Because::Git, error.to_string()))?;
    if ran.ok() {
        return Ok(());
    }
    let said = ran.said();
    if !not_fully_merged(&said) {
        return Err((Because::Git, failure(&ran).to_string()));
    }
    if !(branch.merged || (branch.gone && force)) {
        let words = "git does not see its commits in any branch; a squash merge looks like this, and it can be deleted with the second confirmation";
        return Err((Because::NotMerged, words.to_string()));
    }
    // A merged branch is in the default branch whole, and the tip is checked once more: the one case `-D` is used without being asked.
    if tip_of(root, &branch.name).as_deref() != Some(branch.oid.as_str()) {
        return Err((Because::Git, "it has moved since it was looked at: look again".to_string()));
    }
    git_ok(root, &["branch", "-D", "--", &branch.name], WRITE, false, None).map(|_| ()).map_err(|error| (Because::Git, error.to_string()))
}

// ---- bringing back ----------------------------------------------------------------

/// What one `restore` did: the batch, the branches that are back at their tips, and those whose name is taken again (they are left as
/// they are, and their tips stay kept).
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Restored {
    pub batch: String,
    pub restored: Vec<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub taken: Vec<String>,
}

/// The kept tips: each batch with its names and tips, the batches in the order of their times.
fn kept_tips(root: &Path) -> Result<BTreeMap<i64, Vec<(String, Oid)>>, Error> {
    let ran = git_ok(root, &["for-each-ref", "--format=%(refname)%1f%(objectname)", UNDO], QUICK, true, None)?;
    let mut batches: BTreeMap<i64, Vec<(String, Oid)>> = BTreeMap::new();
    for line in ran.out().lines() {
        let Some((full, oid)) = line.split_once('\x1f') else { continue };
        let Some(rest) = full.strip_prefix(UNDO).and_then(|rest| rest.strip_prefix('/')) else { continue };
        let Some((time, name)) = rest.split_once('/') else { continue };
        let Ok(time) = time.parse::<i64>() else { continue };
        batches.entry(time).or_default().push((name.to_string(), oid.to_string()));
    }
    Ok(batches)
}

/// Lets go of the tips that are older than seven days. Best effort: what cannot be dropped is dropped the next time.
pub fn prune(root: &Path, now: i64) -> Result<usize, Error> {
    let old: Vec<String> = kept_tips(root)?
        .into_iter()
        .filter(|(time, _)| now.saturating_sub(*time) > KEEP_SECS)
        .flat_map(|(time, tips)| tips.into_iter().map(move |(name, _)| undo_ref(&time.to_string(), &name)))
        .collect();
    if old.is_empty() {
        return Ok(0);
    }
    let script: String = old.iter().map(|full| format!("delete {full}\n")).collect();
    git_ok(root, &["update-ref", "--stdin"], WRITE, false, Some(script.as_bytes()))?;
    Ok(old.len())
}

/// Brings back the branches of a batch (the newest when none is named) at the tips they had: a branch whose name is taken again is left as
/// it is. What was brought back is no longer kept.
pub fn restore(root: &Path, batch: Option<&str>, now: i64) -> Result<Restored, Error> {
    let _ = prune(root, now);
    let all = kept_tips(root)?;
    let (time, tips) = match batch {
        Some(named) => {
            let time: i64 = named.parse().map_err(|_| Error::NothingToRestore)?;
            (time, all.get(&time).cloned().ok_or(Error::NothingToRestore)?)
        }
        None => all.into_iter().next_back().ok_or(Error::NothingToRestore)?,
    };
    let batch = time.to_string();
    let mut back = Restored { batch: batch.clone(), ..Restored::default() };
    for (name, oid) in tips {
        let head = format!("refs/heads/{name}");
        // The old value is empty: a branch that is there again is not written over.
        match git_ok(root, &["update-ref", &head, &oid, ""], WRITE, false, None) {
            Ok(_) => {
                let _ = git_ok(root, &["update-ref", "-d", &undo_ref(&batch, &name)], WRITE, false, None);
                back.restored.push(name);
            }
            Err(_) => back.taken.push(name),
        }
    }
    Ok(back)
}

// ---- in words ---------------------------------------------------------------------

/// The time of a call, in seconds since 1970: the `<time>` of a batch, and what the seven days are counted from.
pub fn unix_now() -> i64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |since| i64::try_from(since.as_secs()).unwrap_or(i64::MAX))
}

/// `1 branch`, `3 branches`.
fn branches_of(count: usize) -> String {
    if count == 1 { "1 branch".to_string() } else { format!("{count} branches") }
}

/// Why a branch is offered, in a few words.
pub fn reason(branch: &Candidate) -> &'static str {
    match (branch.gone, branch.merged) {
        (true, true) => "upstream gone, merged",
        (true, false) => "upstream gone",
        (false, _) => "merged",
    }
}

/// What can be cleaned up, as lines for a person: a line for each branch and what is left alone.
pub fn cleanup_text(found: &Cleanup) -> String {
    let mut text = String::new();
    if found.candidates.is_empty() {
        text.push_str("nothing to clean up\n");
    }
    for branch in &found.candidates {
        // The subject is a person's text: one line, with nothing in it that a terminal acts on.
        let subject = inert(&branch.subject).replace(['\n', '\t'], " ");
        text.push_str(&format!("{}  ({})  {}\n", branch.name, reason(branch), subject));
    }
    if found.default.is_none() {
        text.push_str("the project has no default branch (main, master, or what the remote says), so only the branches whose upstream is gone are offered\n");
    }
    if let Some(line) = left_alone_line(&found.left_alone) {
        text.push_str(&format!("{line}\n"));
    }
    text
}

/// What a clean-up did, or would do, as lines for a person.
pub fn cleaned_text(done: &Cleaned) -> String {
    let mut text = String::new();
    if done.dry_run {
        if done.would_delete.is_empty() {
            text.push_str("nothing would be deleted\n");
        } else {
            text.push_str(&format!("would delete {} (nothing is done without --yes):\n", branches_of(done.would_delete.len())));
            for branch in &done.would_delete {
                text.push_str(&format!("  {}  ({})\n", branch.name, reason(branch)));
            }
            let unmerged: Vec<&str> = done.would_delete.iter().filter(|branch| !branch.merged).map(|branch| branch.name.as_str()).collect();
            if !unmerged.is_empty() {
                text.push_str(&format!("git may not see these as merged ({}): they need --force as well\n", unmerged.join(", ")));
            }
        }
    } else if done.deleted.is_empty() {
        text.push_str("nothing was deleted\n");
    } else {
        let names: Vec<&str> = done.deleted.iter().map(|branch| branch.name.as_str()).collect();
        text.push_str(&format!("deleted {}: {}\n", branches_of(names.len()), names.join(", ")));
        if let Some(batch) = &done.batch {
            text.push_str(&format!("bring them back with: cursio git branches restore {batch}\n"));
        }
    }
    for kept in &done.kept {
        text.push_str(&format!("kept {}: {}\n", kept.name, kept.said));
    }
    if done.kept.iter().any(|kept| kept.because == Because::NotMerged) {
        text.push_str("say --force to delete a branch whose upstream is gone and that git does not see as merged\n");
    }
    if let Some(line) = left_alone_line(&done.left_alone) {
        text.push_str(&format!("{line}\n"));
    }
    text
}

/// What a restore did, as lines for a person.
pub fn restored_text(back: &Restored) -> String {
    let mut text = format!("brought back {}: {}\n", branches_of(back.restored.len()), back.restored.join(", "));
    if !back.taken.is_empty() {
        text.push_str(&format!("left as they are, the name is in use again: {}\n", back.taken.join(", ")));
    }
    text
}

#[cfg(test)]
mod hostile_tests;
