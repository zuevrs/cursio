//! What one commit changed, as the Branch view shows it when a commit of its graph is clicked: the files of it, each with what was done to it and how many
//! lines were put in and taken out, and what the commit did to the files as a diff to read. A read only: the folder, the index and the refs are not touched.
//!
//! A commit is compared with its FIRST parent, as the page of a commit does for a merge (what the merge brought in), and one with no parent with nothing. The
//! words that name the commit are a hash, seven to 64 hex digits and nothing else, and git is given the hash it made whole: a branch, a range or a word that
//! has an option in it never reaches git as an argument of its own. `cursio git show` says the files and `cursio git diff --commit` says the diff.

use super::*;
use crate::diff::Count;

/// How many files one answer lists; the others are counted (`Changes::more`).
pub(super) const MOST_LISTED: usize = 400;

/// One file that a commit changed.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Changed {
    pub path: String,
    pub kind: Kind,
    /// Where a file that was renamed came from (`path` is where it went): none for every other file, and for a server from before the field.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub from: Option<String>,
    /// The lines put in and taken out of it; none where git did not say.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub count: Option<Count>,
}

/// What one commit changed.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Changes {
    pub commit: Commit,
    /// It has more than one parent: the files are what it brought in, against the first.
    #[serde(default, skip_serializing_if = "is_false")]
    pub merge: bool,
    /// The files, by name.
    pub files: Vec<Changed>,
    /// How many files the commit changed past the ones that are listed.
    #[serde(default, skip_serializing_if = "is_zero")]
    pub more: usize,
}

/// The commit that a hash names, whole: none when the project has no such commit.
fn whole(root: &Path, hash: &str) -> Result<Option<Oid>, Error> {
    let named = format!("{hash}^{{commit}}");
    let ran = git(root, &["rev-parse", "--verify", "--quiet", &named], QUICK, true, None)?;
    if ran.ok() {
        let oid = ran.out().trim().to_string();
        return Ok((!oid.is_empty() && oid.chars().all(|ch| ch.is_ascii_hexdigit())).then_some(oid));
    }
    // `--quiet` exits with 1 for a name that is no commit; anything else is git refusing the folder or the call.
    if ran.code == Some(1) { Ok(None) } else { Err(failure(&ran)) }
}

/// The commit that the words name, whole. A hash that is no commit of the project is `NoSuchCommit`, and so is anything that is not a hash.
pub(super) fn named_oid(root: &Path, words: &str) -> Result<Oid, Error> {
    let refused = || Error::NoSuchCommit { name: crate::graphemes::head(words, 200).to_string() };
    if !(7..=64).contains(&words.len()) || !words.bytes().all(|byte| byte.is_ascii_hexdigit()) {
        return Err(refused());
    }
    whole(root, words)?.ok_or_else(refused)
}

/// The commit that the words name, whole, and the parents it has (see `named_oid` for what is refused).
fn named(root: &Path, words: &str) -> Result<(Oid, Vec<Oid>), Error> {
    let oid = named_oid(root, words)?;
    // `OID PARENT...`: none after it is a commit with nothing before it, two or more a merge.
    let ran = git_ok(root, &["rev-list", "--parents", "-n", "1", &oid, "--"], QUICK, true, None)?;
    let parents = ran.out().split_whitespace().skip(1).map(str::to_string).collect();
    Ok((oid, parents))
}

/// What `git diff-tree` is given to say what the commit did against its first parent, with `what` for the form of the answer: the two trees of the pair, or
/// the commit's own for one with no parent (`--root`). Renames are looked for (`-M`, which this plumbing does not take from a person's `diff.renames`): a file
/// that moved is one file that was renamed, with the name it had and the name it has.
fn against_first(oid: &str, parents: &[Oid], what: &[&str]) -> Vec<String> {
    let mut args: Vec<String> = ["diff-tree", "-r", "--no-commit-id", "-M", "--no-ext-diff", "--no-textconv", "--no-color"].map(str::to_string).into();
    args.extend(what.iter().map(|word| word.to_string()));
    match parents.first() {
        Some(parent) => args.push(parent.clone()),
        None => args.push("--root".to_string()),
    }
    args.push(oid.to_string());
    args
}

pub(super) fn run(root: &Path, args: &[String]) -> Result<Ran, Error> {
    let args: Vec<&str> = args.iter().map(String::as_str).collect();
    git_ok(root, &args, QUICK, true, None)
}

/// What a letter of `--name-status` says was done to a file.
fn kind_of(letter: &str) -> Kind {
    match letter.chars().next() {
        Some('A') => Kind::Added,
        Some('D') => Kind::Deleted,
        Some('T') => Kind::TypeChanged,
        Some('R') => Kind::Renamed,
        Some('C') => Kind::Copied,
        _ => Kind::Modified,
    }
}

/// A file as `--name-status -z` says it: the path, what was done to it, and where it came from when it was renamed (or copied) from another.
pub(super) type NameStatus = (String, Kind, Option<String>);

/// The files that `git diff-tree --name-status -z -M` said. Each is a letter and a path; a rename is a letter with the share of the file that stayed (`R086`) and
/// the two paths, the one it had first. What stands at the end of an answer that was cut is not a whole file, and is left out. The Branch view reads its own answer the same way.
pub(super) fn parse_said(out: &str) -> Vec<NameStatus> {
    let mut parts = out.split('\0').filter(|part| !part.is_empty());
    let mut found = Vec::new();
    while let Some(letter) = parts.next() {
        let kind = kind_of(letter);
        let from = if matches!(kind, Kind::Renamed | Kind::Copied) { parts.next() } else { None };
        let Some(path) = parts.next() else { break };
        found.push((path.to_string(), kind, from.map(str::to_string)));
    }
    found
}

/// The files that the commit changed, by name, with the lines put in and taken out of each, and who made it and when.
pub fn commit_changes(root: &Path, words: &str) -> Result<Changes, Error> {
    changes_within(root, words, MOST_LISTED)
}

/// `commit_changes` with the most files it lists given: `MOST_LISTED` for the window, a few for a test of the cut.
fn changes_within(root: &Path, words: &str, most: usize) -> Result<Changes, Error> {
    let (oid, parents) = named(root, words)?;
    let commit = commit_of(root, &oid)?;
    let (files, more) = files_by(root, |what| against_first(&oid, &parents, what), most)?;
    Ok(Changes { commit, merge: parents.len() > 1, files, more })
}

/// Who made the commit `oid` (already whole, and known to be one), when, and what it says.
pub(super) fn commit_of(root: &Path, oid: &str) -> Result<Commit, Error> {
    // The author is followed by a `<` and not by a 0x1f (`author_time_subject`).
    let said = git_ok(root, &["log", "-n1", "--no-color", "--no-show-signature", "--encoding=UTF-8", "--format=%H%x1f%h%x1f%an%x3c%at%x1f%s%x1e", oid, "--"], QUICK, true, None)?;
    parse_log(&said.out()).into_iter().next().ok_or_else(|| Error::NoSuchCommit { name: oid.to_string() })
}

/// The files that a pair of trees differ in, by name, with the lines put in and taken out of each, and how many were left out past `most`. `command` gives the
/// `git diff-tree` words for the form of the answer asked (`--name-status -z`, `--numstat -z`), so that what names the pair is said once.
pub(super) fn files_by(root: &Path, command: impl Fn(&[&str]) -> Vec<String>, most: usize) -> Result<(Vec<Changed>, usize), Error> {
    let ran = run(root, &command(&["--name-status", "-z"]))?;
    let mut all = parse_said(&ran.out());
    all.sort_by(|a, b| a.0.cmp(&b.0));
    // A list that git's output was cut in the middle of has files that nobody read: it says there are more.
    let more = all.len().saturating_sub(most).max(usize::from(ran.cut));
    all.truncate(most);
    // The lines of a file that moved are counted under the name it has now (`diff::parse_numstat`), once: the row is one.
    let counts = if all.is_empty() { Default::default() } else { crate::diff::parse_numstat(&run(root, &command(&["--numstat", "-z"]))?.stdout) };
    let files = all.into_iter().map(|(path, kind, from)| Changed { count: counts.get(&path).copied(), path, kind, from }).collect();
    Ok((files, more))
}

/// The name that the file `path` had before the commit, when the commit renamed it to `path`: none for a file that was not renamed. A patch of a file that
/// moved is asked for with both names (`commit_patch`): git sees a rename only where it is shown the two ends of it.
fn name_before(root: &Path, oid: &str, parents: &[Oid], path: &str) -> Result<Option<String>, Error> {
    let ran = run(root, &against_first(oid, parents, &["--name-status", "-z"]))?;
    Ok(parse_said(&ran.out()).into_iter().find(|(now, _, _)| now == path).and_then(|(_, _, from)| from))
}

/// What the commit did to one file, or to every file when none is named, as a diff to read (`diff::parse`): what git writes for the file between the
/// commit's first parent and the commit, with the names of the two sides as `a/` and `b/` whatever the person's config says of prefixes. A file that the
/// commit renamed is read with the name it had as well, and the patch is the move and the lines that changed in it, not a new file.
pub fn commit_patch(root: &Path, words: &str, path: Option<&str>) -> Result<String, Error> {
    let (oid, parents) = named(root, words)?;
    let spec = path.map(spec).transpose()?;
    let before = match path {
        Some(path) => name_before(root, &oid, &parents, &clean(path)?)?,
        None => None,
    };
    let mut args = against_first(&oid, &parents, &["-p", PREFIXES[0], PREFIXES[1], "--unified=3"]);
    if let Some(spec) = spec {
        args.push("--".to_string());
        args.push(spec);
        args.extend(before.map(|before| format!(":(top,literal){before}")));
    }
    run(root, &args).map(|ran| ran.out())
}

#[cfg(test)]
mod tests;
