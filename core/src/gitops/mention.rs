//! What a commit or a branch says, as text that an agent can be given (`@git:` in the field of a Thread): the commit with its message and its patch, and a
//! branch as the commits it has that the trunk has not and the change they make. A read only: the folder, the index and the refs are not touched, and a name is
//! looked at before git is given it.

use super::*;

/// How many commits of a branch are listed in what is given of it.
pub const MOST_BRANCH_COMMITS: usize = 30;

/// The names that a project's trunk usually has, in the order a branch is compared with them.
const TRUNKS: [&str; 4] = ["main", "master", "origin/main", "origin/master"];

/// What `Beyond` lists a commit as: the short hash, what it said, and who made it and how long ago.
const LISTED: &str = "--format=%h %s (%an, %ar)";

/// A branch as it is told to an agent.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Beyond {
    /// The trunk it is compared with (`main`): none for the trunk itself and for a project that has none of the usual names.
    pub base: Option<String>,
    /// The commits, a line each, newest first: those the trunk has not, or where there is no trunk the newest of the branch.
    pub commits: Vec<String>,
    /// What those commits change, as `git diff TRUNK...BRANCH` writes it; empty where there is no trunk or nothing is beyond it.
    pub patch: String,
}

/// One commit as `git show` words it: who made it, when, what was said, which files it changed and by how many lines, and then the patch. A merge is shown as git shows
/// a merge.
pub fn commit_text(root: &Path, rev: &str) -> Result<String, Error> {
    if !show::revision_word(rev) {
        return Err(Error::BadName { name: crate::graphemes::head(rev, 200).to_string() });
    }
    let named = format!("{rev}^{{commit}}");
    let args = ["show", "--no-color", "--no-ext-diff", "--no-textconv", "--no-renames", "--stat", "--patch", "--unified=3", PREFIXES[0], PREFIXES[1], &named, "--"];
    git_ok(root, &args, QUICK, true, None).map(|ran| ran.out())
}

/// What a branch has that the trunk has not. The branch is given to git by its whole name, so that a tag of the same name is not read in its place.
pub fn branch_beyond(root: &Path, name: &str) -> Result<Beyond, Error> {
    if !branch_name(name) {
        return Err(Error::BadName { name: crate::graphemes::head(name, 200).to_string() });
    }
    let tip = base_ref::full(root, name);
    let trunks = base_ref::Branches::find(&TRUNKS, |args| git(root, args, QUICK, true, None).ok().filter(Ran::ok).map(|ran| ran.out()));
    // The first of the usual names that is another branch and parts from this one somewhere.
    let base = TRUNKS.iter().filter(|trunk| **trunk != name).find_map(|trunk| {
        let whole = trunks.full(trunk);
        let parted = git(root, &["merge-base", &whole, &tip], QUICK, true, None).ok().filter(Ran::ok).is_some_and(|ran| !ran.out().trim().is_empty());
        parted.then(|| (trunk.to_string(), whole))
    });
    let most = format!("-n{MOST_BRANCH_COMMITS}");
    let Some((base, whole)) = base else {
        let ran = git_ok(root, &["log", &most, "--no-color", "--no-show-signature", LISTED, &tip, "--"], QUICK, true, None)?;
        return Ok(Beyond { base: None, commits: ran.out().lines().map(str::to_string).collect(), patch: String::new() });
    };
    let beyond = format!("{whole}..{tip}");
    let ran = git_ok(root, &["log", &most, "--no-color", "--no-show-signature", LISTED, &beyond, "--"], QUICK, true, None)?;
    let range = format!("{whole}...{tip}");
    let patch = git_ok(root, &["diff", "--no-color", "--no-ext-diff", "--no-textconv", "--no-renames", PREFIXES[0], PREFIXES[1], "--unified=3", &range, "--"], QUICK, true, None)?.out();
    Ok(Beyond { base: Some(base), commits: ran.out().lines().map(str::to_string).collect(), patch })
}
