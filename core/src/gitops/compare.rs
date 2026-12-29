//! How one commit differs from another, whichever two commits a person picked: the files that differ between their two trees, each with what was done to it
//! and the lines put in and taken out, and what that did to a file as a diff to read. A read only: nothing is checked out, and the folder, its files, the index,
//! HEAD and the refs are left as they are.
//!
//! The pair is in order. The first is what the change is FROM and the second what it is TO (`git diff FIRST SECOND`), so the same two commits the other way round
//! say the same files with the opposite change (a file that is added is deleted). Only the two trees are compared: not the commits' parents, not the point where
//! they parted, not the files of the folder. So the commits may stand in a line, have parted, or be a merge, and the answer is the same kind of thing for each.
//! The words that name a commit are a hash, as for one commit (`commit::named_oid`): a hash that the project does not have is `NoSuchCommit`, and is never
//! read as HEAD or as the files of the folder. `cursio git diff --from A --to B` says the files and the diff.

use super::commit::{self, Changed};
use super::*;

/// How the two commits of a comparison stand to each other in history, which says what the change between their trees is.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum Standing {
    /// The same commit twice: nothing differs.
    Same,
    /// The first is behind the second: all that the first has is in the second, and the change is what came after it.
    After,
    /// The first is ahead of the second: the change goes back to what the second was.
    Before,
    /// Each has commits that the other has not. `base` is the newest commit that both have, none when they have no history in common (or when git could
    /// not see it, in a clone that holds part of the history).
    Parted {
        #[serde(default, skip_serializing_if = "Option::is_none")]
        base: Option<Oid>,
    },
}

/// How the second of two commits differs from the first.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Compare {
    /// What the change is from.
    pub from: Commit,
    /// What the change is to.
    pub to: Commit,
    pub standing: Standing,
    /// The files that differ, by name.
    pub files: Vec<Changed>,
    /// How many files differ past the ones that are listed.
    #[serde(default, skip_serializing_if = "is_zero")]
    pub more: usize,
}

/// The two commits of a comparison, whole, in the order they were given: a name that is no commit of the project (the one that was asked for first is refused
/// first) leaves nothing to compare.
fn pair(root: &Path, from: &str, to: &str) -> Result<(Oid, Oid), Error> {
    Ok((commit::named_oid(root, from)?, commit::named_oid(root, to)?))
}

/// What `git diff-tree` is given to say how the tree of `to` differs from the tree of `from`, with `what` for the form of the answer. Renames are looked for
/// (`-M`, which this plumbing does not take from a person's `diff.renames`): a file that moved is one file that was renamed, with the name it had and the name
/// it has. The trees are named by the hashes that were made whole, so that no name that git could read otherwise (`HEAD`, a branch, the files of the folder)
/// is in the call.
fn between(from: &str, to: &str, what: &[&str]) -> Vec<String> {
    let mut args: Vec<String> = ["diff-tree", "-r", "-M", "--no-ext-diff", "--no-textconv", "--no-color"].map(str::to_string).into();
    args.extend(what.iter().map(|word| word.to_string()));
    args.push(from.to_string());
    args.push(to.to_string());
    args
}

/// How the two stand to each other, by the newest commit that they have in common.
fn standing(root: &Path, from: &str, to: &str) -> Result<Standing, Error> {
    if from == to {
        return Ok(Standing::Same);
    }
    let ran = git(root, &["merge-base", from, to], QUICK, true, None)?;
    match ran.code {
        Some(0) => {
            let base = ran.out().trim().to_string();
            Ok(if base == from {
                Standing::After
            } else if base == to {
                Standing::Before
            } else {
                Standing::Parted { base: Some(base) }
            })
        }
        // `merge-base` exits with 1 when the two have no commit in common.
        Some(1) => Ok(Standing::Parted { base: None }),
        _ => Err(failure(&ran)),
    }
}

/// The files that differ between the commit `from` and the commit `to`, by name, with the lines put in and taken out of each, and who made the two commits and
/// when. `from` and `to` are hashes (seven to 64 hex digits).
pub fn compare_changes(root: &Path, from: &str, to: &str) -> Result<Compare, Error> {
    compare_within(root, from, to, commit::MOST_LISTED)
}

/// `compare_changes` with the most files it lists given: `MOST_LISTED` for the window, a few for a test of the cut.
fn compare_within(root: &Path, from: &str, to: &str, most: usize) -> Result<Compare, Error> {
    let (from, to) = pair(root, from, to)?;
    let (first, second) = (commit::commit_of(root, &from)?, commit::commit_of(root, &to)?);
    let standing = standing(root, &from, &to)?;
    // The same commit has no difference to ask git for.
    let (files, more) = if standing == Standing::Same { (Vec::new(), 0) } else { commit::files_by(root, |what| between(&from, &to, what), most)? };
    Ok(Compare { from: first, to: second, standing, files, more })
}

/// The name that the file `path` had in `from` when `to` has it as `path`: none for a file that was not renamed. A patch of a file that moved is asked for with
/// both names (`compare_patch`): git sees a rename only where it is shown the two ends of it.
fn name_before(root: &Path, from: &str, to: &str, path: &str) -> Result<Option<String>, Error> {
    let ran = commit::run(root, &between(from, to, &["--name-status", "-z"]))?;
    Ok(commit::parse_said(&ran.out()).into_iter().find(|(now, _, _)| now == path).and_then(|(_, _, before)| before))
}

/// What the change from `from` to `to` did to one file, or to every file when none is named, as a diff to read (`diff::parse`): what git writes for the file
/// between the two trees, with the names of the two sides as `a/` (in `from`) and `b/` (in `to`) whatever the person's config says of prefixes. A file that
/// was renamed is read with the name it had as well, and the patch is the move and the lines that changed in it, not a new file.
pub fn compare_patch(root: &Path, from: &str, to: &str, path: Option<&str>) -> Result<String, Error> {
    let (from, to) = pair(root, from, to)?;
    let spec = path.map(spec).transpose()?;
    if from == to {
        return Ok(String::new());
    }
    let before = match path {
        Some(path) => name_before(root, &from, &to, &clean(path)?)?,
        None => None,
    };
    let mut args = between(&from, &to, &["-p", PREFIXES[0], PREFIXES[1], "--unified=3"]);
    args.push("--".to_string());
    if let Some(spec) = spec {
        args.push(spec);
        args.extend(before.map(|before| format!(":(top,literal){before}")));
    }
    commit::run(root, &args).map(|ran| ran.out())
}

#[cfg(test)]
mod tests;
