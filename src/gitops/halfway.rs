//! A branch switch that a hook of the person's stopped halfway (b381, fix153 t2).
//!
//! `git checkout NEW` writes the index and the files of the folder first and moves HEAD last. Since git 2.50 a `reference-transaction` hook is asked
//! for that last move too, and one that says no leaves the folder with the files of NEW and HEAD on the old branch: every file that the two
//! branches do not share shows as a change that is staged, and a commit would put the other branch's files on this one. The call fails in git's own
//! words, which do not say that the folder moved.
//!
//! This says so, from what the folder holds and not from what git said (the words change with the version and with the hook): after a switch that
//! failed it looks, once and with calls that only look, whether HEAD is still on the old branch while the index has the entry of the other branch for
//! EVERY file that the two branches differ in. A refusal that touched nothing leaves the index as the old branch has it, so it is never taken for this.
//!
//! Nothing is put back, here or by the window. `git checkout OLD` leaves such a folder as it is (`Already on OLD`), and `git reset --hard` would throw
//! away what the person changed since; the one command that puts the old files back and keeps what the person changed is shown to them, with a button
//! that copies it (`way_back`), and they run it.

use super::*;
use std::collections::HashMap;

/// The branch HEAD is on, by its short name; none where HEAD is on a commit or the project has none yet.
pub(super) fn head_branch(root: &Path) -> Option<String> {
    let ran = git(root, &["symbolic-ref", "-q", "--short", "HEAD"], QUICK, true, None).ok()?;
    let name = ran.out().trim().to_string();
    (ran.ok() && !name.is_empty()).then_some(name)
}

/// What `diff-tree` or `diff-index` said with `--raw -z`, as the entry each path has on the side that is new: its mode and its hash. A deleted path has
/// the empty mode and a hash of zeros on both sides of the comparison, so that it is told the same way as any other.
fn entries(said: &str) -> HashMap<String, (String, String)> {
    let mut found = HashMap::new();
    let mut parts = said.split('\0').filter(|part| !part.is_empty());
    while let (Some(meta), Some(path)) = (parts.next(), parts.next()) {
        let fields: Vec<&str> = meta.trim_start_matches(':').split(' ').collect();
        if let [_, mode, _, hash, _status] = fields.as_slice() {
            found.insert(path.to_string(), (mode.to_string(), hash.to_string()));
        }
    }
    found
}

/// The branch that a switch to `name` goes to, as `checkout` finds it (the project's own, else the one branch of a remote that has the name), by the name it has
/// and the commit at its tip. None where there is none or two remotes have one.
fn tip_of(root: &Path, name: &str) -> Result<Option<(String, String)>, Error> {
    let all = branches(root)?;
    if let Some(own) = all.iter().find(|branch| branch.name == name) {
        return Ok(Some((own.name.clone(), own.oid.clone())));
    }
    let mut theirs = all.iter().filter(|branch| branch.remote && branch.switch_name() == name);
    Ok(match (theirs.next(), theirs.next()) {
        (Some(only), None) => Some((only.name.clone(), only.oid.clone())),
        _ => None,
    })
}

/// What the folder of a project holds of `new` (the name that `new` went by, a remote's branch with its remote in front of it), when a switch from
/// `old` to it stopped halfway: HEAD is still on `old`, and the index has the entry of `new` for every file that the two branches differ in. None
/// where the folder is whole (the switch did not begin, or it ended, or it was mended since), and where there is nothing to tell the two by (the
/// branches hold the same files).
pub fn halfway(root: &Path, old: &str, new: &str) -> Result<Option<String>, Error> {
    if head_branch(root).as_deref() != Some(old) {
        return Ok(None);
    }
    let Some((held, tip)) = tip_of(root, new)? else { return Ok(None) };
    // Both calls end their revisions with `--`: a file or a folder called `HEAD` at the top of the project makes a bare `HEAD` a name that is a revision and a path, which git refuses.
    let apart = git(root, &["diff-tree", "-r", "-z", "--raw", "--no-renames", "HEAD", &tip, "--"], QUICK, true, None)?;
    if !apart.ok() {
        // A project with no commit yet has no files of the old branch to be halfway from.
        return Ok(None);
    }
    let wanted = entries(&apart.out());
    if wanted.is_empty() {
        return Ok(None);
    }
    let staged = git_ok(root, &["diff-index", "--cached", "-z", "--raw", "--no-renames", "HEAD", "--"], QUICK, true, None)?;
    let held_by_index = entries(&staged.out());
    Ok(wanted.iter().all(|(path, entry)| held_by_index.get(path) == Some(entry)).then_some(held))
}

/// What a switch that failed is, once the folder has been looked at: the second kind where it stopped halfway, and the error as it was in every other
/// case (the call is still a failure, and what it said is still what it said).
pub(super) fn told(root: &Path, old: Option<&str>, branch: &str, error: Error) -> Error {
    let Some(old) = old.filter(|old| *old != branch) else { return error };
    match halfway(root, old, branch) {
        Ok(Some(held)) => Error::Halfway { old: old.to_string(), new: held },
        _ => error,
    }
}

/// The sentence for a person, as the note of the window and the line of the command line say it. A first draft: its words are the owner's to settle.
pub fn words(old: &str, new: &str) -> String {
    tr_f!(
        "The switch stopped halfway: a hook of yours refused it. Your folder holds the files of {} but the branch is still {}.",
        one_line(new),
        one_line(old)
    )
}

/// The one command that puts the files of `old` back in a folder that a switch to `new` stopped halfway in: the two-tree merge from what the index holds
/// (the files of `new`) to `old`, which keeps what the person changed since, leaves the index as HEAD has it, and where their change is in the way of
/// it refuses and changes nothing.
pub fn way_back(old: &str, new: &str) -> String {
    format!("git read-tree -m -u {} {}", crate::handoff::shell_word(new), crate::handoff::shell_word(old))
}

#[cfg(test)]
mod tip_tests;
