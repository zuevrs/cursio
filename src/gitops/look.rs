//! What git says of a Worktree that another program works in, read once for a look that changes nothing: where HEAD is, which files differ from the commit the Worktree was made from, which of
//! them differ from HEAD (what is not committed yet), which files git does not know yet, and the patch with no lines around the changes.
//!
//! Nothing here writes. Every call asks git to take no lock, so that a commit that the agent makes at the same moment is not made to fail by it, and no call goes into a submodule's own files.
//! `git diff` still brings the index up to date and writes it back when a file has another time than the index holds and the same content, whatever is said of locks, so the diffs are asked not to
//! (`diff.autoRefreshIndex`). Such a file is then listed with no name for what it holds now: the reader of the lists tells it from a change by the patch, which has a header only for a file whose
//! content differs.
//! The whole look has one budget of time: a slow disk or a very large Worktree gives a look that says it ran out of time, never a wait without an end. What git says is kept to a bound of bytes and
//! cut at the end of a whole record, so that a list that was cut has no half a name in it. The caller is an engine that holds no window; a window that asks puts this on a thread of its own.

use super::*;
use std::time::Instant;

/// What one look takes and keeps, at most.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Bounds {
    /// How long the whole look may go on.
    pub time: Duration,
    /// How many bytes of each list of files are kept.
    pub listed: usize,
    /// How many bytes of the patch are kept.
    pub patch: usize,
}

impl Default for Bounds {
    fn default() -> Bounds {
        Bounds { time: Duration::from_secs(20), listed: 512 * 1024, patch: 1024 * 1024 }
    }
}

/// One thing that git said, as much of it as was kept.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) struct Part {
    pub bytes: Vec<u8>,
    /// There was more than was kept: it was cut at the end of the last whole record.
    pub cut: bool,
    /// It was asked and git answered. False where the time ran out before it was asked, or where git refused.
    pub read: bool,
}

/// What a look found.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Looked {
    /// The commit that HEAD is on.
    pub head: String,
    /// The files that differ from the commit the Worktree was made from, as `git diff --raw -z -M` says them (the folder as it is now, committed or not).
    pub against: Part,
    /// How many lines of each were put in and taken out (`--numstat -z -M`).
    pub counts: Part,
    /// The files that differ from HEAD: what is not committed.
    pub uncommitted: Part,
    /// The files that the commits made since the Worktree was made differ in.
    pub committed: Part,
    /// The files that git does not know yet and does not ignore (`ls-files --others -z`).
    pub fresh: Part,
    /// The patch of the first, with no lines of context, as git writes it.
    pub patch: Part,
    /// Some of what was to be asked was not asked, for the budget of time was spent.
    pub ran_out: bool,
}

/// What git said, kept to `most` bytes and cut after the last `end` that is within them.
fn kept(ran: Option<Result<Ran, Error>>, most: usize, end: u8) -> Part {
    let Some(Ok(ran)) = ran else { return Part::default() };
    if !ran.ok() {
        return Part::default();
    }
    let mut cut = ran.cut;
    let mut bytes = ran.stdout;
    if bytes.len() > most {
        let whole = bytes[..most].iter().rposition(|byte| *byte == end).map_or(0, |at| at + 1);
        bytes.truncate(whole);
        cut = true;
    }
    Part { bytes, cut, read: true }
}

/// Reads the Worktree at `root`, which was made from the commit `base` (a whole object name: a name that is not one is refused before git is run with it). An error is why nothing can be
/// said: no git, no repository, a commit that is not there any more, a HEAD that names no commit, or a first call that was not given time.
pub(crate) fn read(root: &Path, base: &str, bounds: Bounds) -> Result<Looked, Error> {
    if !graph::is_oid(base) {
        return Err(Error::BadName { name: crate::graphemes::head_bytes(base, 80).to_string() });
    }
    let began = Instant::now();
    let mut ran_out = false;
    let mut ask = |args: &[&str]| -> Option<Result<Ran, Error>> {
        let patience = bounds.time.saturating_sub(began.elapsed()).min(QUICK);
        if patience.is_zero() {
            ran_out = true;
            return None;
        }
        Some(git(root, args, patience, true, None))
    };
    let head = match ask(&["rev-parse", "--verify", "-q", "HEAD"]) {
        Some(Ok(ran)) if ran.ok() => ran.out().trim().to_string(),
        Some(Ok(ran)) => return Err(failure(&ran)),
        Some(Err(error)) => return Err(error),
        None => return Err(Error::Timeout { secs: bounds.time.as_secs() }),
    };
    if !graph::is_oid(&head) {
        return Err(Error::Failed { code: None, output: "HEAD names no commit".to_string() });
    }
    // What the files are called, whatever a person's settings say of how a diff is shown: no program of theirs is run for it, no text is converted, a submodule's own files are not entered.
    let common = ["--no-color", "--no-ext-diff", "--no-textconv", "--ignore-submodules=dirty"];
    let list = |extra: &[&str], from: &str, to: Option<&str>| -> Vec<String> {
        let mut args: Vec<String> = ["-c", "diff.autoRefreshIndex=false", "diff"].iter().map(|word| word.to_string()).collect();
        args.extend(extra.iter().map(|word| word.to_string()));
        args.extend(common.iter().map(|word| word.to_string()));
        args.push(from.to_string());
        args.extend(to.map(str::to_string));
        args.push("--".to_string());
        args
    };
    let run = |ask: &mut dyn FnMut(&[&str]) -> Option<Result<Ran, Error>>, args: Vec<String>| {
        let words: Vec<&str> = args.iter().map(String::as_str).collect();
        ask(&words)
    };
    let against = run(&mut ask, list(&["--raw", "-z", "-M", "--no-abbrev"], base, None));
    // Without the list of what changed there is nothing to say of it: git said why not.
    let against = match against {
        Some(Err(error)) => return Err(error),
        Some(Ok(ran)) if !ran.ok() => return Err(failure(&ran)),
        other => kept(other, bounds.listed, 0),
    };
    let counts = kept(run(&mut ask, list(&["--numstat", "-z", "-M"], base, None)), bounds.listed, 0);
    let uncommitted = kept(run(&mut ask, list(&["--raw", "-z", "--no-renames", "--no-abbrev"], "HEAD", None)), bounds.listed, 0);
    let committed = if head == base {
        Part { read: true, ..Part::default() }
    } else {
        kept(run(&mut ask, list(&["--raw", "-z", "--no-renames", "--no-abbrev"], base, Some("HEAD"))), bounds.listed, 0)
    };
    let fresh = kept(ask(&["ls-files", "--others", "--exclude-standard", "--no-empty-directory", "-z"]), bounds.listed, 0);
    let patch = kept(
        run(&mut ask, list(&["-U0", "-M", "--src-prefix=a/", "--dst-prefix=b/"], base, None)),
        bounds.patch,
        b'\n',
    );
    Ok(Looked { head, against, counts, uncommitted, committed, fresh, patch, ran_out })
}
