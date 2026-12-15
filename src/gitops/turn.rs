//! What the commits that a turn made are, read after the turn (`b2072`, N17): the commits that HEAD's own log says were made (`commit`, `commit (amend)`,
//! `commit (merge)`) since the commit it stood at when the turn began, each with its hash, its subject and what it changed, and what they changed together.
//! The Thread says `Committed 3f9a2c1 · 4 files +133 −1` from this, so no word that the agent typed is read: what the repository says of itself is.
//!
//! HEAD's log is what tells a commit from a pull, a checkout, a reset or a rebase, which move HEAD too and which nobody committed in this turn: only the
//! entries that say `commit` count, and a turn whose start is not in the log any more (the log is bounded, and a branch that was switched or rewritten
//! has another history) says nothing. A read only: the folder, the index and the refs are not touched, and a hash is looked at before git is given it.

use super::*;

/// The most commits of one turn that are listed; the rest are counted.
pub const MOST_MADE: usize = 6;
/// How many entries of HEAD's log are read for where the turn began.
const LOG_DEPTH: usize = 60;

/// One commit that a turn made.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct Made {
    pub oid: Oid,
    pub short: String,
    pub subject: String,
    pub files: usize,
    pub added: usize,
    pub removed: usize,
}

/// What a turn did in git: the commits it made, the newest first (`more` were left out past `MOST_MADE`), and what they changed together, which is not the sum
/// of what each changed (a file that two of them touched is one file).
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash)]
pub struct Turn {
    /// The branch HEAD is on when the commits are read; none where it is on no branch.
    pub branch: Option<String>,
    pub commits: Vec<Made>,
    pub more: usize,
    pub files: usize,
    pub added: usize,
    pub removed: usize,
}

/// The commits that HEAD's log (`%H %gs` for each entry, the newest first) says were made after the turn began at `base`: their hashes, the newest first. None
/// where the log does not reach `base`: the turn's start is not known, and nothing is said of it.
pub fn commits_after(log: &str, base: &str) -> Option<Vec<String>> {
    let mut made = Vec::new();
    for entry in log.lines() {
        let Some((oid, subject)) = entry.split_once('\x1f') else { continue };
        if oid == base {
            return Some(made);
        }
        // `commit: words`, `commit (amend): words`, `commit (merge): words`, `commit (initial): words`: what a pull, a checkout, a reset or a rebase says is another word.
        if subject.starts_with("commit") && !made.iter().any(|seen| seen == oid) {
            made.push(oid.to_string());
        }
    }
    None
}

/// What `git show --numstat` said in the format that `made_since` asks for: a record for each commit, which begins with `\x1e` and has the hash, the short
/// hash and the subject on its first line (divided by `\x1f`) and, after a blank line, a line `ADDED<TAB>REMOVED<TAB>PATH` for each file (a file that is not text
/// says `-` for both: it is a file and has no lines).
pub fn parse_made(said: &str) -> Vec<Made> {
    let mut found = Vec::new();
    // A record begins with the mark, after the line break that ends the one before (the first, at the start of the text): a subject has no line break, so a
    // mark in one begins nothing.
    for record in said.split("\n\x1e") {
        let record = record.strip_prefix('\x1e').unwrap_or(record);
        let (first, rest) = record.split_once('\n').unwrap_or((record, ""));
        // The subject is a commit's words and may hold the mark that ends a field: it is all that is left of the line after the other two.
        let mut fields = first.splitn(3, '\x1f');
        let (Some(oid), Some(short), Some(subject)) = (fields.next(), fields.next(), fields.next()) else { continue };
        let mut made = Made { oid: oid.to_string(), short: short.to_string(), subject: subject.to_string(), files: 0, added: 0, removed: 0 };
        for line in rest.lines().filter(|line| !line.trim().is_empty()) {
            let mut parts = line.splitn(3, '\t');
            let (Some(added), Some(removed), Some(path)) = (parts.next(), parts.next(), parts.next()) else { continue };
            if path.is_empty() {
                continue;
            }
            made.files += 1;
            made.added += added.parse::<usize>().unwrap_or(0);
            made.removed += removed.parse::<usize>().unwrap_or(0);
        }
        found.push(made);
    }
    found
}

/// What the turn that began with HEAD at `base` made: none where nothing was committed, or where nothing can be said (`base` is no hash, git has no log of HEAD,
/// the log does not reach `base`). The commits are those that the log says were made, whoever made them (the agent, or the person from the panel while the turn
/// went on): it is what happened to the branch in that time.
pub fn made_since(root: &Path, base: &str) -> Result<Option<Turn>, Error> {
    if !graph::is_oid(base) {
        return Ok(None);
    }
    let count = format!("-n{LOG_DEPTH}");
    // `--no-show-signature`: with a person's `log.showSignature` git would check the signature of each signed commit among these entries (a program is run for each), and nothing it says is read.
    let ran = git(root, &["reflog", "show", "--no-color", "--no-show-signature", "--format=%H%x1f%gs", &count, "HEAD", "--"], QUICK, true, None)?;
    if !ran.ok() {
        return Ok(None);
    }
    let Some(all) = commits_after(&ran.out(), base).filter(|all| !all.is_empty()) else { return Ok(None) };
    let more = all.len().saturating_sub(MOST_MADE);
    let listed: Vec<&str> = all.iter().take(MOST_MADE).map(String::as_str).filter(|oid| graph::is_oid(oid)).collect();
    if listed.is_empty() {
        return Ok(None);
    }
    // `--root`: the first commit of a project shows its files, whatever `log.showRoot` a person has set.
    let mut args = vec!["show", "--no-color", "--no-show-signature", "--no-renames", "--numstat", "--root", "--format=%x1e%H%x1f%h%x1f%s"];
    args.extend(listed.iter().copied());
    args.push("--");
    let shown = git_ok(root, &args, QUICK, true, None)?;
    let commits = parse_made(&shown.out());
    if commits.is_empty() {
        return Ok(None);
    }
    // What they changed together: from where the turn began to the newest of them, as git counts it (a file that two of them touched is one file).
    let ran = git(root, &["diff", "--numstat", "-z", "--no-renames", "--no-ext-diff", base, listed[0], "--"], QUICK, true, None)?;
    let (files, added, removed) = if ran.ok() {
        let counts = crate::diff::parse_numstat(&ran.stdout);
        (counts.len(), counts.values().map(|count| count.added).sum(), counts.values().map(|count| count.removed).sum())
    } else {
        together(&commits)
    };
    let branch = git(root, &["symbolic-ref", "-q", "HEAD"], QUICK, true, None).ok().filter(Ran::ok).and_then(|ran| branch_said(&ran.out()));
    Ok(Some(Turn { branch, commits, more, files, added, removed }))
}

/// What the listed commits changed, added up: what is said where git would not count what they changed together.
fn together(commits: &[Made]) -> (usize, usize, usize) {
    (commits.iter().map(|made| made.files).sum(), commits.iter().map(|made| made.added).sum(), commits.iter().map(|made| made.removed).sum())
}
