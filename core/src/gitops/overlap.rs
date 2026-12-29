//! Whether two helpers' Worktrees of one repository changed the same file, asked while both are at work (`server_overlap`). Nothing here knows
//! a window or a pane: it is given folders and says which of their Worktrees clash on which paths.
//!
//! A Worktree is found WITHOUT git: a linked worktree has a `.git` FILE that names `.../worktrees/NAME` in the repository's own folder, and
//! that folder's `commondir` names the repository, so which folders are two Worktrees of one repository is read from files. Fewer than two,
//! and no git is run at all. The person's own checkout (a `.git` folder) is not a Worktree here, and two helpers in one Worktree are one.
//!
//! What a Worktree changed is the paths that differ from where it left the repository's trunk (`main`, `master`, `origin/main` or
//! `origin/master`, as `base_merge_oid` finds the base of the Branch view): `git diff --name-only --no-renames MERGE-BASE` says the committed
//! changes and the changes of tracked files that are not committed yet (a rename is its old and its new path, a delete is the path), and
//! `git ls-files --others --exclude-standard` the files git does not know yet. Two Worktrees CLASH on a path that is in both sets when the two
//! files are not byte for byte the same (the same change made twice will merge): that is read from the two folders, never from git.
//!
//! A path whose file in a Worktree is what the trunk has is not that Worktree's change to merge, and is left out of a clash: the pull request
//! of a helper that was squash-merged puts its work on the trunk as one commit and leaves its own commits out of the trunk's history, so the
//! merge base of that Worktree is still where it was cut and every path it changed is in its set. That is asked only of the two Worktrees of a
//! clash that would be told (`taken`), by one more `git diff` of each against the trunk and the remote's trunk of the same name.
//!
//! Cheap and sure, in this order: every call is `--no-optional-locks` with `GIT_OPTIONAL_LOCKS=0` (a person's checkout never gets an index
//! lock from it) and `GIT_NO_LAZY_FETCH=1`, and the whole question has `DEADLINE`, files and all. A git that does not know a switch, a call
//! that is late, a file that cannot be read: the answer is `None`, which is no warning and not a wrong one. A set is cut at `MOST_PATHS`,
//! and a clash with a set that was cut is `many`.

use super::*;
use std::collections::BTreeSet;
use std::path::PathBuf;

/// How long the whole question has, whatever the number of calls to git and of files to compare (`probe::DEADLINE`'s).
pub const DEADLINE: Duration = Duration::from_secs(2);

/// How many paths one Worktree is read for. A Worktree that changed more is cut here, and what it clashes on is `many`.
pub const MOST_PATHS: usize = 3_000;

/// Two Worktrees that changed the same files.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Clash {
    /// The two Worktrees, as indexes of `Overlap::worktrees`, the lower first.
    pub a: usize,
    pub b: usize,
    /// The paths that both changed and that are not the same file in both, in the order of their bytes, as a line shows them (a name that is
    /// not text has the letters it has, and a control character is a `?`).
    pub paths: Vec<String>,
    /// One of the two was cut at `MOST_PATHS`: there are more clashes than `paths` say.
    pub many: bool,
}

/// A Worktree: where it is, and which of the folders that were given are in it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Tree {
    pub root: PathBuf,
    pub inside: Vec<usize>,
}

/// What was found in the folders that were given.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Overlap {
    /// Each Worktree that has a partner in its repository.
    pub worktrees: Vec<Tree>,
    /// The pairs that clash, in the order of their Worktrees.
    pub clashes: Vec<Clash>,
}

/// Not known: late, or unreadable. It is never told as a clash and never as none.
struct Unknown;

/// The Worktree of a folder, from the files alone: its root and the repository's own folder. None for a folder that is not in a linked
/// worktree (the person's checkout has a `.git` folder), or whose `.git` file does not name one.
fn linked_worktree(folder: &Path) -> Option<(PathBuf, PathBuf)> {
    let folder = crate::os_fs::canonical(folder).ok()?;
    for root in folder.ancestors() {
        let dot = root.join(".git");
        let Ok(meta) = std::fs::symlink_metadata(&dot) else { continue };
        if !meta.is_file() {
            return None;
        }
        let text = crate::os_fs::read_note(&dot)?;
        let admin = crate::os_fs::canonical(&crate::facts::gitdir_of(&text, root)?).ok()?;
        // A submodule's `.git` file names `.git/modules/NAME` and has no `commondir`: only a linked worktree names `.git/worktrees/NAME`.
        if admin.parent()?.file_name()? != "worktrees" {
            return None;
        }
        let common = crate::os_fs::read_note(&admin.join("commondir"))?;
        let common = crate::os_fs::canonical(admin.join(common.trim())).ok()?;
        return Some((root.to_path_buf(), common));
    }
    None
}

/// The Worktrees of the folders that were given, grouped by repository, a repository with two or more of them only: its Worktrees, each with
/// the indexes of the folders in it.
fn grouped(folders: &[PathBuf]) -> Vec<Vec<(PathBuf, Vec<usize>)>> {
    type Trees = Vec<(PathBuf, Vec<usize>)>;
    let mut repos: Vec<(PathBuf, Trees)> = Vec::new();
    for (at, folder) in folders.iter().enumerate() {
        let Some((root, common)) = linked_worktree(folder) else { continue };
        let repo = match repos.iter().position(|(known, _)| *known == common) {
            Some(repo) => repo,
            None => {
                repos.push((common, Vec::new()));
                repos.len() - 1
            }
        };
        let trees = &mut repos[repo].1;
        match trees.iter_mut().find(|(known, _)| *known == root) {
            Some((_, inside)) => inside.push(at),
            None => trees.push((root, vec![at])),
        }
    }
    repos.into_iter().map(|(_, trees)| trees).filter(|trees| trees.len() >= 2).collect()
}

/// The calls of one question to one git, and the time that is left for them.
struct Calls<'a> {
    program: &'a Path,
    until: Instant,
}

impl Calls<'_> {
    /// One call in what is left of the time: what it said when it ended well, none when git refused (a git too old for a switch says so with
    /// an exit that is not 0), and `Unknown` when it was not done in time.
    fn git(&self, dir: &Path, args: &[&str]) -> Result<Option<Ran>, Unknown> {
        let left = self.until.saturating_duration_since(Instant::now());
        if left < Duration::from_millis(20) {
            return Err(Unknown);
        }
        let mut all = vec!["--no-optional-locks", "-c", "core.fsmonitor=false", "-c", "core.quotepath=off"];
        all.extend_from_slice(args);
        let envs = [("GIT_OPTIONAL_LOCKS", "0"), ("GIT_NO_LAZY_FETCH", "1")];
        match run(self.program, dir, &all, &envs, None, left) {
            Ok(ran) if ran.ok() => Ok(Some(ran)),
            Ok(_) => Ok(None),
            Err(Trouble::Timeout) => Err(Unknown),
            Err(_) => Ok(None),
        }
    }

    fn late(&self) -> bool {
        Instant::now() >= self.until
    }
}

/// The trunk of the repository, as the WHOLE name of a ref that exists (`refs/heads/main`, not `main`: a tag of the same name would be read
/// first for the short one, b439): the first of the usual ones, in one call.
fn trunk_of(calls: &Calls, root: &Path) -> Result<Option<String>, Unknown> {
    let refs = ["refs/heads/main", "refs/heads/master", "refs/remotes/origin/main", "refs/remotes/origin/master"];
    let mut args = vec!["for-each-ref", "--format=%(refname)"];
    args.extend_from_slice(&refs);
    let Some(ran) = calls.git(root, &args)? else { return Ok(None) };
    let said = ran.out();
    let there: Vec<&str> = said.lines().map(str::trim).collect();
    Ok(refs.into_iter().find(|name| there.contains(name)).map(str::to_string))
}

/// The paths that one Worktree changed, as bytes, and whether the list was cut.
struct Changes {
    paths: BTreeSet<Vec<u8>>,
    /// The paths of `paths` that are files git does not know yet: git says nothing of them against a trunk (`taken`).
    loose: BTreeSet<Vec<u8>>,
    cut: bool,
}

/// What a Worktree changed since it left `trunk`. None when git could not say (a detached head with nothing in common, an old git).
fn changes(calls: &Calls, root: &Path, trunk: &str) -> Result<Option<Changes>, Unknown> {
    let Some(base) = calls.git(root, &["merge-base", trunk, "HEAD"])? else { return Ok(None) };
    let base = base.out().trim().to_string();
    if !super::graph::is_oid(&base) {
        return Ok(None);
    }
    let Some(tracked) = calls.git(root, &["diff", "--name-only", "-z", "--no-renames", "--no-ext-diff", "--ignore-submodules=all", &base, "--"])? else {
        return Ok(None);
    };
    let Some(loose) = calls.git(root, &["ls-files", "-z", "--others", "--exclude-standard"])? else { return Ok(None) };
    let mut found = Changes { paths: BTreeSet::new(), loose: BTreeSet::new(), cut: tracked.cut || loose.cut };
    for (said, unknown) in [(&tracked.stdout, false), (&loose.stdout, true)] {
        for path in said.split(|byte| *byte == 0).filter(|path| !path.is_empty()) {
            if found.paths.len() >= MOST_PATHS && !found.paths.contains(path) {
                found.cut = true;
                break;
            }
            found.paths.insert(path.to_vec());
            if unknown {
                found.loose.insert(path.to_vec());
            }
        }
    }
    Ok(Some(found))
}

/// The paths of `changes` whose file in this Worktree is what the trunk has, which is work that landed there and is not left to merge (a squash
/// merge: see the top of this file). The trunk is the one that was found and the remote's branch of that name, for a folder that has fetched
/// and not pulled. Only the files that git knows are asked about: it lists no file of the trunk's that is not in the folder's index. A diff
/// that git refused (no such remote branch) or that was cut says nothing, and nothing is then taken.
fn taken(calls: &Calls, root: &Path, trunk: &str, changes: &Changes) -> Result<BTreeSet<Vec<u8>>, Unknown> {
    let remote = trunk.strip_prefix("refs/heads/").map(|name| format!("refs/remotes/origin/{name}"));
    let mut taken = BTreeSet::new();
    for kept in std::iter::once(trunk).chain(remote.as_deref()) {
        let args = ["diff", "--name-only", "-z", "--no-renames", "--no-ext-diff", "--ignore-submodules=all", kept, "--"];
        let Some(differs) = calls.git(root, &args)? else { continue };
        if differs.cut {
            continue;
        }
        let differs: BTreeSet<&[u8]> = differs.stdout.split(|byte| *byte == 0).filter(|path| !path.is_empty()).collect();
        taken.extend(changes.paths.iter().filter(|path| !changes.loose.contains(*path) && !differs.contains(path.as_slice())).cloned());
    }
    Ok(taken)
}

/// Whether the two paths are the same file: both gone, both links to one place, or two files of one length and one content. Anything else (one
/// gone, a folder, a file and a link) is not. A file is read in pieces, and the time is looked at between them.
fn same_file(calls: &Calls, a: &Path, b: &Path) -> Result<bool, Unknown> {
    use std::io::Read;
    let (first, second) = (std::fs::symlink_metadata(a), std::fs::symlink_metadata(b));
    let gone = |found: &std::io::Result<std::fs::Metadata>| found.as_ref().is_err_and(|error| error.kind() == std::io::ErrorKind::NotFound);
    if gone(&first) && gone(&second) {
        return Ok(true);
    }
    if gone(&first) != gone(&second) {
        return Ok(false);
    }
    let (Ok(first), Ok(second)) = (first, second) else { return Err(Unknown) };
    if first.file_type() != second.file_type() {
        return Ok(false);
    }
    if first.file_type().is_symlink() {
        return Ok(std::fs::read_link(a).map_err(|_| Unknown)? == std::fs::read_link(b).map_err(|_| Unknown)?);
    }
    if !first.is_file() || first.len() != second.len() {
        return Ok(false);
    }
    let (mut left, mut right) = (std::fs::File::open(a).map_err(|_| Unknown)?, std::fs::File::open(b).map_err(|_| Unknown)?);
    let (mut one, mut other) = (vec![0u8; 64 * 1024], vec![0u8; 64 * 1024]);
    loop {
        if calls.late() {
            return Err(Unknown);
        }
        let got = left.read(&mut one).map_err(|_| Unknown)?;
        if got == 0 {
            return Ok(true);
        }
        right.read_exact(&mut other[..got]).map_err(|_| Unknown)?;
        if one[..got] != other[..got] {
            return Ok(false);
        }
    }
}

/// A path as a line shows it: its letters, and a `?` for each control character.
fn shown(path: &[u8]) -> String {
    String::from_utf8_lossy(path).chars().map(|letter| if letter.is_control() { '?' } else { letter }).collect()
}

/// Which of the Worktrees that these folders are in clash, as far as can be told in `DEADLINE`. None when it could not be told.
pub fn find(folders: &[PathBuf]) -> Option<Overlap> {
    // The tests of the server run real git on a machine that is busy with other tests, and a process that is not run for two seconds
    // (held still, or starved) is late whatever git did: what they check is what the question says, not how fast it was asked. The app's
    // own time is `DEADLINE`, and never more.
    #[cfg(any(test, test_support))]
    let patience = DEADLINE.max(Duration::from_secs(30));
    #[cfg(not(any(test, test_support)))]
    let patience = DEADLINE;
    find_with(&disk::git()?, folders, patience)
}

/// The same with a git of its own and a time of its own, which is how a test gives it a git that is old or slow.
pub(super) fn find_with(program: &Path, folders: &[PathBuf], patience: Duration) -> Option<Overlap> {
    let groups = grouped(folders);
    let mut found = Overlap::default();
    if groups.is_empty() {
        return Some(found);
    }
    let calls = Calls { program, until: Instant::now() + patience };
    for trees in groups {
        let first = found.worktrees.len();
        found.worktrees.extend(trees.iter().map(|(root, inside)| Tree { root: root.clone(), inside: inside.clone() }));
        let Ok(Some(trunk)) = trunk_of(&calls, &trees[0].0) else {
            if calls.late() {
                return None;
            }
            continue;
        };
        let mut sets: Vec<Option<Changes>> = Vec::new();
        for (root, _) in &trees {
            match changes(&calls, root, &trunk) {
                Ok(set) => sets.push(set),
                Err(Unknown) => return None,
            }
        }
        let mut took: Vec<Option<BTreeSet<Vec<u8>>>> = vec![None; sets.len()];
        for (low, a) in sets.iter().enumerate() {
            for (high, b) in sets.iter().enumerate().skip(low + 1) {
                let (Some(a), Some(b)) = (a, b) else { continue };
                if a.paths.is_disjoint(&b.paths) {
                    continue;
                }
                for (at, set) in [(low, a), (high, b)] {
                    if took[at].is_none() {
                        match taken(&calls, &trees[at].0, &trunk, set) {
                            Ok(gone) => took[at] = Some(gone),
                            Err(Unknown) => return None,
                        }
                    }
                }
                let mut paths = Vec::new();
                for path in a.paths.intersection(&b.paths) {
                    if took[low].as_ref().is_some_and(|gone| gone.contains(path)) || took[high].as_ref().is_some_and(|gone| gone.contains(path)) {
                        continue;
                    }
                    let name = crate::os_fs::os_str_from_bytes(path);
                    match same_file(&calls, &trees[low].0.join(&name), &trees[high].0.join(&name)) {
                        Ok(true) => {}
                        Ok(false) => paths.push(shown(path)),
                        Err(Unknown) => return None,
                    }
                }
                if !paths.is_empty() {
                    found.clashes.push(Clash { a: first + low, b: first + high, paths, many: a.cut || b.cut });
                }
            }
        }
    }
    Some(found)
}
