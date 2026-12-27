//! The result of a task as one value: a short summary that is always there and details that open.
//!
//! The summary says where the result stands, how much was changed, how the checks that count came out (passed, failed, skipped, not run and unknown, apart), how many warnings were read from the diff,
//! how the assistant's own claims fare against the checks, and what is missing. The details name each file and each check with a link to where it can be read, each warning with the line it was read
//! from, and each claim with its verdict. Nothing is asked for here: whoever has the rows of the Thread, the pull request or the runs that were kept puts them in, and what is not there is said to be
//! missing and is not made up. No check is run, no model is asked and nothing is written.

use super::flag::{self, Agreed, Flag, MOST_FLAGS};
use super::link::{self, CheckRow, FileRow, Section};
use super::stand::Standing;
use super::*;
use crate::chat::Item;

/// What the Thread and the services told of a task.
#[derive(Clone, Copy, Default)]
pub struct Facts<'a> {
    /// The agent's name for the Thread that does the task, and its rows as the Thread has them.
    pub thread: Option<(&'a str, &'a [Item])>,
    pub pull: Option<&'a crate::gitops::Pr>,
    /// Runs that Cursio made and kept.
    pub runs: &'a [RunRecord],
    /// Folders that were agreed in so many words. Where there are none, the folder that the task was set to work in is the scope when it is one below the root of the Worktree.
    pub agreed: Option<&'a Agreed>,
    /// What was kept of an earlier look at the same task, to tell it from this one.
    pub kept: Option<&'a Stamp>,
    /// Which folder the Worktree of the task was when its result was first looked at, for a record that kept none of its own (`Operation::tree`, which is asked first). A folder at the same path that is
    /// another one now was taken away and made again, and what is in it is another task's: it is not read for this result. None where the first look could not tell, and nothing is then claimed.
    pub folder: Option<WorktreeId>,
}

/// What is missing from a result, or limits what it can say.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "gap", rename_all = "snake_case")]
pub enum Gap {
    /// The rows of the Thread were not given: no command of it was seen.
    NoThread,
    /// The rows that were given are of another Thread than the one that does the task, and none of them was taken in.
    ThreadMismatch { which: Mismatch },
    /// No check of any kind was seen. That is not that every check passed.
    NoChecks,
    /// No folders were agreed, so no path was compared with a scope.
    NoScope,
    /// A list of files or the patch was cut at its bound or ran out of time: what is shown is a part.
    Partly,
    /// The assistant may not be used in the task's folder now, so nothing of the project is shown.
    Withheld,
}

/// How the claims of an assistant fared against the checks that were seen.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct ClaimTally {
    pub supported: usize,
    pub partly: usize,
    pub contradicted: usize,
    pub unsupported: usize,
    pub outdated: usize,
    pub noted: usize,
}

impl ClaimTally {
    fn of(claims: &[Claim]) -> ClaimTally {
        let mut tally = ClaimTally::default();
        for claim in claims {
            match claim.verdict {
                Verdict::Supported { .. } => tally.supported += 1,
                Verdict::Partly { .. } => tally.partly += 1,
                Verdict::Contradicted { .. } => tally.contradicted += 1,
                Verdict::Unsupported => tally.unsupported += 1,
                Verdict::Outdated => tally.outdated += 1,
                Verdict::Noted => tally.noted += 1,
            }
        }
        tally
    }
}

/// The short form: always there, one line of facts and what is missing.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Summary {
    pub standing: Standing,
    /// The commit the Worktree stands on, and how much of it is not committed; none where it could not be looked at.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub revision: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub dirty: Option<Dirty>,
    pub files: Totals,
    pub checks: Tally,
    /// How many warnings were read from the diff, whether or not they all fit in the details.
    pub flags: usize,
    pub claims: ClaimTally,
    pub gaps: Vec<Gap>,
}

/// The long form: what the summary adds up, row by row.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Details {
    pub files: Section<FileRow>,
    pub checks: Section<CheckRow>,
    pub flags: Section<Flag>,
    pub claims: Vec<Claim>,
}

/// What can be said of one task now.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Assessment {
    pub binding: Binding,
    /// When it was looked at (seconds since 1970).
    pub at: u64,
    pub summary: Summary,
    pub details: Details,
    /// What to keep to tell a later look from this one; none where nothing could be looked at.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub stamp: Option<Stamp>,
}

mod transfer;

impl Assessment {
    /// The report row can reopen before the helper log. Only the counters
    /// survive that boundary. Never reconstruct output links or claim support.
    pub(crate) fn restore_counts(&mut self, task: &Operation) {
        if self.binding != Binding::of(task) || !self.summary.gaps.contains(&Gap::NoChecks)
            || self.summary.gaps.iter().any(|gap| matches!(gap, Gap::Withheld | Gap::ThreadMismatch { .. }))
            || !matches!(self.summary.standing, Standing::Current | Standing::Stale { .. })
        {
            return;
        }
        let Some(proof) = saved::Proof::read(task) else { return };
        if !proof.has_snapshot() || proof.partial || proof.checks == Tally::default() {
            return;
        }
        let current = proof.matches(self);
        self.summary.checks = proof.checks.for_files(current);
        if current && let Some(claims) = proof.claims {
            self.summary.claims = claims;
        } else if !current {
            for claim in &mut self.details.claims {
                if claim.verdict == Verdict::Unsupported {
                    claim.verdict = Verdict::Outdated;
                }
            }
            self.summary.claims = ClaimTally::of(&self.details.claims);
        }
        self.summary.gaps.retain(|gap| *gap != Gap::NoChecks);
    }

    /// Rebuild both sides from the live, snapshot-matched review. The persisted
    /// list names destinations only and must never authorize a deletion by itself.
    pub(crate) fn transfer_paths(&self, task: &Operation, proof: &saved::Proof, safe: impl Fn(&str) -> bool) -> Option<Vec<String>> {
        let place = task.place.as_ref()?;
        if self.binding != Binding::of(task) || !proof.matches(self) || !proof.transferable()
            || self.details.files.more != 0 || proof.files != proof.paths.len()
        {
            return None;
        }
        // An ignored replacement at the old name may be absent from Git's
        // untracked list. It must not turn a reviewed deletion into an edit.
        let root = std::path::Path::new(&place.path);
        let changes = self.details.files.rows.iter().map(|row| {
            let change = &row.change;
            (change.path.as_str(), change.was.as_deref(), change.kind)
        });
        transfer::manifest(&proof.paths, changes, |path| !super::blocks::private_path(path) && safe(path), |old| {
            root.join(old).symlink_metadata().is_err_and(|error| error.kind() == std::io::ErrorKind::NotFound)
        })
    }

    /// Whether another result says the same of the same task, whenever it was looked at: what a replay gives again is not a new result.
    pub fn same_as(&self, other: &Assessment) -> bool {
        let stamp = |result: &Assessment| result.stamp.as_ref().map(|stamp| (stamp.binding.clone(), stamp.anchor.clone()));
        self.binding == other.binding && self.summary == other.summary && self.details == other.details && stamp(self) == stamp(other)
    }
}

/// A look that read a folder that is another one than the one that the result is of (`was`: the folder the task ended in, or the one that was first looked at) did not look at the Worktree of the task: that
/// folder was taken away and made again at the same path, and what is in it is another task's. It is said to be gone, with nothing of what was read. Where no folder was kept, or the disk does not tell this
/// one, nothing is claimed.
fn remade(looked: Look, task: &Operation, was: Option<WorktreeId>) -> Look {
    let now = match (&looked, was, &task.place) {
        (Look::Seen(_), Some(_), Some(place)) => WorktreeId::of(std::path::Path::new(&place.path)),
        _ => None,
    };
    match (was, now) {
        (Some(was), Some(now)) if was != now => Look::Unavailable(Why::Gone),
        _ => looked,
    }
}

/// Looks at one task, once, and says what it changed and which checks were seen. It reads the Worktree with `witness` after `reach` has said that the assistant may still be used in the task's folder.
/// It waits for the disk for the time that the witness is given at most, so it belongs in a background task and never on the thread that draws.
pub fn assess(task: &Operation, now: u64, reach: &dyn Reach, witness: &dyn Witness, facts: &Facts) -> Assessment {
    let binding = Binding::of(task);
    // The folder that the Worktree was when the task ended is the one that the result is of, where the record kept it: a first look that is made after that (a window that began after Cursio started
    // again) is held to it, and not to whatever stands at the path by then. The folder that a first look found is what is left for a record that kept none.
    let was = task.tree.filter(|_| task.report.is_some()).or(facts.folder);
    let looked = remade(look(task, now, reach, witness), task, was);
    let withheld = matches!(&looked, Look::Unavailable(Why::Revoked { .. }));
    let mut gaps = Vec::new();
    let mut observed = Vec::new();
    let mut edits = Vec::new();
    let mut folders = Default::default();
    if withheld {
        gaps.push(Gap::Withheld);
    } else {
        match facts.thread {
            None => gaps.push(Gap::NoThread),
            Some((name, items)) => match from_thread(items, name, &binding) {
                Ok(told) => {
                    observed.extend(told.checks);
                    edits = told.edits;
                    folders = told.folders;
                }
                Err(which) => gaps.push(Gap::ThreadMismatch { which }),
            },
        }
        if let Some(pull) = facts.pull {
            observed.extend(from_pull(pull));
        }
        observed.extend(from_runs(facts.runs));
        if observed.is_empty() {
            gaps.push(Gap::NoChecks);
        }
    }
    let seen = match &looked {
        Look::Seen(seen) => Some(seen),
        Look::Unavailable(_) => None,
    };
    let mut standing = Standing::of(&looked, task, facts.kept);
    // After reopening a Thread there is no in-memory stamp. A file can be
    // removed or restored without leaving a timestamp newer than the report.
    if matches!(standing, Standing::Current) && let Some(files) = seen
        && task.other.contains_key(super::saved::FIELD)
        && !super::saved::Proof::previous_round(task)
    {
        match super::saved::Proof::read(task) {
            Some(proof) if proof.differs(&files.anchor, files.changes.totals.files) => {
                standing = Standing::Stale { causes: vec![Cause::Files] };
            }
            Some(proof) if proof.has_snapshot() && !proof.partial => {}
            _ => standing = Standing::Unproven,
        }
    }
    let mut checks = check::settle_in(observed, &edits, seen.map(|seen| &seen.anchor), &folders);
    // Thread calls carry no snapshot of their own. A later look cannot date them to the new patch.
    let incomplete = seen.is_some_and(|seen| seen.changes.partly || !seen.patch.whole);
    let unplaced = incomplete || matches!(standing, Standing::Unproven);
    if unplaced || matches!(standing, Standing::Stale { .. }) {
        for check in &mut checks {
            if check.currency == Currency::Current && (incomplete || matches!(check.seen.source, Source::Thread { .. })) {
                check.currency = if unplaced { Currency::Unplaced } else { Currency::Changed };
            }
        }
    }
    let claims = match &task.report {
        Some(report) if !withheld => claims(super::claim::complete(&report.text, report.cut), &checks),
        _ => Vec::new(),
    };
    let thread = facts.thread.map(|(name, _)| name).unwrap_or("");
    let mut details = Details { checks: link::check_rows(&checks, thread), claims, ..Details::default() };
    let mut files = Totals::default();
    let (mut revision, mut dirty, mut flags) = (None, None, 0);
    if let Some(seen) = seen {
        let agreed = facts.agreed.cloned().or_else(|| task.place.as_ref().and_then(Agreed::of));
        if agreed.is_none() {
            gaps.push(Gap::NoScope);
        }
        if incomplete {
            gaps.push(Gap::Partly);
        }
        let found = flag::read(&seen.changes, &seen.patch, agreed.as_ref());
        flags = found.len();
        details.files = link::file_rows(&seen.changes, &seen.patch);
        details.flags = Section::of(found, MOST_FLAGS);
        files = seen.changes.totals.clone();
        revision = Some(seen.anchor.revision.clone());
        dirty = Some(seen.anchor.dirty);
    }
    let summary = Summary { standing, revision, dirty, files, checks: tally(&checks), flags, claims: ClaimTally::of(&details.claims), gaps };
    Assessment { binding, at: now, summary, details, stamp: seen.map(|seen| seen.stamp()) }
}
