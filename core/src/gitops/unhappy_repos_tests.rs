//! The odd states that a person's repository is in, against what the window asks of git (the audit `night_git_unhappy_repos`).
//!
//! A real repository is never as clean as the one of a test: it has no commit yet, or stands on none; a merge, a rebase, a cherry-pick or a revert stopped
//! in it on a conflict; a git that died left its lock; it is a shallow clone, a linked Worktree whose main folder was moved, a bare one, a submodule's;
//! its files have names that a shell would take for something else; its owner has hooks, a signing key that is not there, a pager and a colour setting
//! for git; its remote is gone, or is slow, or says no. Each state here is a small repository made with the real `git` in a folder of the test's own
//! (`Place`: the home, the global config and the hooks are the test's, never the person's), and each operation that the window offers is run in a COPY of
//! it, so that one state is asked everything and no answer disturbs the next.
//!
//! What a cell must keep, whatever the state says (`Cell::check`): no panic; an end within the bound of the call; words that are one line, in the
//! person's language of the window and not git's raw `fatal:` or an `(os error N)`; a failure that is a stated one for `--json` (the error round-trips);
//! and, when the call refused, the folder and the index exactly as they were (`status --porcelain=v2 -z`, `ls-files -s`, the files). A call that only
//! looks leaves everything as it was, whatever it answers. The table is printed as `CELL state | operation | what it said` lines: run a test of this
//! file with `--nocapture` and the lines are the matrix of the report.

#[cfg(windows)]
use super::tests::{escaped, slashed};
use super::tests::Place;
use super::*;
use crate::testkit::matrix::Matrix;
use crate::testkit::slack_for;
use crate::{checkpoint, worktree};
use std::cell::{Cell, OnceCell, RefCell};
use std::collections::BTreeMap;
use std::fs;
use std::path::PathBuf;
use std::time::SystemTime;
// `Path`, `Duration` and `Instant` come with `super::*`.

// ---- a folder of the test's own ----------------------------------------------------------------------------------------------------

/// What the states are made in: the place, and a number that makes each folder differ from the one before.
struct Lab<'a> {
    place: &'a Place,
    made: Cell<usize>,
    /// The cells that failed, in all the states that were run: one state's failure does not hide the table of the next.
    failed: RefCell<Vec<String>>,
}

impl<'a> Lab<'a> {
    fn new(place: &'a Place) -> Lab<'a> {
        Lab { place, made: Cell::new(0), failed: RefCell::new(Vec::new()) }
    }

    /// Fails the test, after the whole table was printed, when a cell of it failed.
    fn finish(&self) {
        let failed = self.failed.borrow();
        assert!(failed.is_empty(), "{} cells failed:\n{}", failed.len(), failed.join("\n"));
    }

    /// A folder that is not there yet, in the place: a WORLD, which is a project, what it follows, and what else a state has beside them. Every path that
    /// git writes into a world's own files is inside it, so that a copy can be made whole (`copy_world`).
    fn folder(&self) -> PathBuf {
        self.made.set(self.made.get() + 1);
        self.place.dir.join(format!("w{:04}", self.made.get()))
    }

    fn git(&self, dir: &Path, args: &[&str]) -> String {
        self.place.git(dir, args)
    }

    /// Git, whatever it says: the outcome is the test's to read.
    fn raw(&self, dir: &Path, args: &[&str]) -> std::process::Output {
        self.place.raw(dir, args)
    }

    fn write(&self, repo: &Path, file: &str, text: &str) {
        self.place.write(repo, file, text);
    }

    fn save(&self, repo: &Path, message: &str) -> Oid {
        self.place.save(repo, message)
    }

    /// A project in a world, made as `Place::repo` makes one (an empty template, `main` as its first branch), and the world's folder.
    fn init(&self, world: &Path, name: &str) -> PathBuf {
        let name = format!("{}/{name}", world.file_name().and_then(|name| name.to_str()).unwrap());
        self.place.repo(&name)
    }

    fn bare(&self, world: &Path, name: &str) -> PathBuf {
        let name = format!("{}/{name}", world.file_name().and_then(|name| name.to_str()).unwrap());
        self.place.bare(&name)
    }

    /// A copy of a whole world, with the paths that git wrote into its own files (the remote's address, where a linked Worktree is, where a submodule's
    /// git folder is) pointing into the copy. The time of a lock is kept, so that a lock that was old stays old.
    fn copy_world(&self, from: &Path) -> PathBuf {
        let to = self.folder();
        copy_tree(from, &to);
        rebase_paths(&to, &from.display().to_string(), &to.display().to_string());
        #[cfg(windows)]
        {
            rebase_paths(&to, &slashed(from), &slashed(&to));
            rebase_paths(&to, &escaped(from), &escaped(&to));
        }
        to
    }
}

fn copy_tree(from: &Path, to: &Path) {
    fs::create_dir_all(to).unwrap();
    for entry in fs::read_dir(from).unwrap() {
        let entry = entry.unwrap();
        let (source, target) = (entry.path(), to.join(entry.file_name()));
        let kind = entry.file_type().unwrap();
        if kind.is_symlink() {
            crate::os_fs::symlink(fs::read_link(&source).unwrap(), &target).unwrap();
        } else if kind.is_dir() {
            copy_tree(&source, &target);
        } else {
            fs::copy(&source, &target).unwrap();
            if source.extension().is_some_and(|ext| ext == "lock") {
                let when = fs::metadata(&source).unwrap().modified().unwrap();
                crate::os_fs::set_modified(&target, when).unwrap();
            }
        }
    }
}

/// Puts `new` where `old` was written in the files of a world that name a folder of it: git's config, the file that says where a linked Worktree's git
/// folder is, the file `.git` of a Worktree and of a submodule.
fn rebase_paths(dir: &Path, old: &str, new: &str) {
    for entry in fs::read_dir(dir).unwrap().flatten() {
        let Ok(kind) = entry.file_type() else { continue };
        let path = entry.path();
        if kind.is_dir() {
            if entry.file_name() != "objects" {
                rebase_paths(&path, old, new);
            }
        } else if kind.is_file()
            && matches!(entry.file_name().to_str(), Some("config" | "gitdir" | ".git" | "commondir"))
            && let Ok(text) = fs::read_to_string(&path)
            && text.contains(old)
        {
            fs::write(&path, text.replace(old, new)).unwrap();
        }
    }
}

// ---- what a state is, and what is the same after a refusal -------------------------------------------------------------------------

/// A state that was made: the world that holds it, the folder that has its files (the top of the project), and the folder that the calls are made in.
struct Built {
    world: PathBuf,
    /// From the world's folder.
    top: String,
    root: String,
    /// What no call may touch, whatever it answers, from the world's folder: a file that is ignored, a file that a link leads out to.
    keep: Vec<String>,
}

impl Built {
    fn new(world: PathBuf, top: &str, root: &str) -> Built {
        Built { world, top: top.to_string(), root: root.to_string(), keep: Vec::new() }
    }

    fn plain(world: PathBuf) -> Built {
        Built::new(world, "repo", "repo")
    }

    fn keeping(mut self, names: &[&str]) -> Built {
        self.keep = names.iter().map(|name| name.to_string()).collect();
        self
    }
}

/// What git says of a project, in four answers: what the folder and the index are, the commit, and every ref and what it is at (a branch that a refused
/// call made is a change).
#[derive(Clone, Debug, PartialEq, Eq)]
struct Told {
    status: String,
    index: String,
    head: String,
    refs: String,
}

/// What a person would find of a project: what git says of the folder and the index, the commit, the locks, and every file by what it holds.
///
/// What git says is asked of git, four processes, and it is most of what a cell costs (a state is asked 33 calls, and each of them takes a snap after it, so
/// a state started 132 gits of this kind and 33 of the calls' own): so it is asked when a comparison needs it. A snap that is taken to be compared at once
/// (`snap_later`) is asked only when the bytes of the world are not the same as the other's (`still`), because git's answers are made of the bytes it reads,
/// and where those are the same it cannot say another thing. One that is to be compared after the call has been made (`snap`) is asked before.
struct Snap<'l> {
    lab: &'l Lab<'l>,
    top: PathBuf,
    /// The world's own path, which is not in what git says of it: a world and its copies differ in where they are.
    here: String,
    told: OnceCell<Told>,
    /// A hash of every byte of the world that git reads but its objects, and of every file of the project (`still_of`).
    still: u64,
    /// The names, in the git folder, that say an operation is stopped in the middle (a merge, a pick, a revert, a rebase, a bisect): ending one is a change.
    marks: Vec<String>,
    locks: Vec<String>,
    files: BTreeMap<String, String>,
    /// What `Built::keep` names, by what it holds: the same after every call.
    kept: BTreeMap<String, String>,
}

impl Snap<'_> {
    /// What git says of the project, asked now if it was not asked before.
    fn told(&self) -> &Told {
        self.told.get_or_init(|| {
            let said = |args: &[&str]| {
                let out = self.lab.raw(&self.top, args);
                format!("{:?} {}|{}", out.status.code(), String::from_utf8_lossy(&out.stdout), String::from_utf8_lossy(&out.stderr)).replace(&self.here, "<world>")
            };
            Told {
                status: said(&["--no-optional-locks", "status", "--porcelain=v2", "-z", "--branch"]),
                index: said(&["ls-files", "-s", "-z"]),
                head: said(&["rev-parse", "HEAD"]),
                refs: said(&["for-each-ref", "--format=%(refname) %(objectname)"]),
            }
        })
    }
}

impl PartialEq for Snap<'_> {
    /// The same project: the same stopped operations, locks, files and kept files, and the same bytes of the world or, where those are not the same, the same
    /// answers of git (a call may rewrite the index only to say again what it had, which is no change of what a person has).
    fn eq(&self, other: &Snap<'_>) -> bool {
        self.marks == other.marks && self.locks == other.locks && self.files == other.files && self.kept == other.kept && (self.still == other.still || self.told() == other.told())
    }
}

/// The calls that may end a stopped operation: a commit concludes a merge, a pick or a revert; a switch leaves it, as `git checkout` does.
const MAY_END: [&str; 5] = ["commit", "commit_amend", "commit_paths", "switch", "create_branch"];

/// The calls that ask the remote, and so may move where its branches are in this project (and how far ahead or behind this one is): that is what a fetch is.
const ASKS_THE_REMOTE: [&str; 3] = ["push", "push_first", "pull_ff_only"];

/// Cells whose answer is known, is not what it should be, and is HIS to decide (the report's `For him`: the way to mend it changes what a person
/// sees, or there are two ways): the state, the call and what it is. A cell that is on the list and is fine now fails, so that the list only shrinks.
/// What `git diff` and `git apply` do in a folder that git does not trust (it is of another owner): they go on as if outside a repository, and say what a program
/// outside of one says (`unknown option `cached'`, `Could not access 'HEAD'`, `Not a git repository`, which Cursio takes for a folder that is no repository).
const OUTSIDE: &str = "git goes on with `diff` and `apply` as if outside a repository when it does not trust the folder, and says what a program outside of one says; a window shows a project as one that is not a repository (a second question to git, and the line that tells him to trust the folder, are words he decides)";

const HIS: &[(&str, &str, &str)] = &[
    ("merge_conflict", "unstage_all", "a button that unstages ends a merge that is in conflict, and settles it (refuse, or leave the conflicts alone and unstage the rest?)"),
    ("cherry_pick_conflict", "unstage_all", "the same, for a cherry-pick stopped on a conflict"),
    ("revert_conflict", "unstage_all", "the same, for a revert stopped on a conflict"),
    ("hook_post_checkout_fails", "discard", "git runs the hook after it has done the work, and its exit status is the checkout's: a thing that was done is told as a failure"),
    ("hook_post_checkout_fails", "switch", "the same: the branch was left and the call says it failed"),
    ("hook_post_checkout_fails", "create_branch", "the same: the branch was made and left for, and the call says it failed"),
    ("hook_post_checkout_fails", "worktree make", "git adds the Worktree and then runs the hook, and its exit status is the call's: the folder and the branch are made, the call says it could not make them, and says `Preparing worktree` and not what the hook said (roll back, or keep the task and say the hook failed?)"),
    ("dubious_ownership words", "diff_unstaged", OUTSIDE),
    ("dubious_ownership words", "diff_staged", OUTSIDE),
    ("dubious_ownership words", "diff_head", OUTSIDE),
    ("dubious_ownership words", "hunks", OUTSIDE),
    ("dubious_ownership words", "stage_hunk", OUTSIDE),
    ("dubious_ownership words", "unstage_hunk", OUTSIDE),
    ("dubious_ownership words", "revert_hunk", OUTSIDE),
    ("sparse", "checkpoint snapshot", "a file outside the sparse definition (a new one an agent made at the top) makes `git add -A` fail, and no checkpoint is made (`add --sparse` where git has it, or leave the file out and say so?)"),
];

/// Cells that are his to decide only where the git that runs the audit does what older gits did not (`git_asks_the_hook_for_head`): the audit was written on
/// git 2.39 (the Mac mini's), and a Mac with a newer git and the runner of CI meet the other behaviour. On a git that does not, the cell must be clean, as any other.
/// (Found in r121, when the audit met git 2.50.1: plain `git checkout other --` in a project with such a hook leaves what the cell found, so it is git's own.)
const HIS_WITH_NEW_GIT: &[(&str, &str, &str)] = &[(
    "hook_reference_transaction_fails",
    "switch",
    "git 2.50 and newer ask a `reference-transaction` hook for the move of HEAD too, AFTER `checkout` has written the index and the files: a hook that says no leaves \
     them as the other branch has them and HEAD where it was (`git checkout other --` does the same; `refuse_if_locked` knows of this order for a lock, and a call cannot \
     know that a hook will say no). Since fix153 t2 the call SAYS so (`Error::Halfway`, `gitops::halfway`, with the one command that puts the files back, `way_back`) and the \
     window shows one note and turns the Commit buttons off; the folder is still left as git left it, for to put the files back could lose what the person had changed \
     (`checkout OLD` does not, `reset --hard` does), so whether the call is to do it itself is still his",
)];

/// Whether the git that runs this audit asks a `reference-transaction` hook for the move of HEAD that ends a `checkout`, and so stops there, after the folder
/// and the index were written, when the hook says no. Git 2.39 does not ask for HEAD and the checkout is whole. It is asked of git itself, with a project of its
/// own and no hook of the person's, once for the whole run; where it cannot be asked (a step of the probe fails) the answer is no, and a cell that is not clean fails.
pub(super) fn git_asks_the_hook_for_head() -> bool {
    static ASKS: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *ASKS.get_or_init(|| {
        let Some(program) = crate::disk::git() else { return false };
        let dir = std::env::temp_dir().join(format!("cursio-hook-probe-{}", std::process::id()));
        let (repo, hooks) = (dir.join("repo"), dir.join("hooks"));
        let _ = fs::remove_dir_all(&dir);
        if fs::create_dir_all(&repo).is_err() || fs::create_dir_all(&hooks).is_err() {
            return false;
        }
        #[cfg(unix)]
        crate::testkit::stage::executable(&hooks.join("reference-transaction"), "#!/bin/sh\nexit 1\n");
        #[cfg(windows)]
        crate::testkit::stage_windows::shell_script(&hooks.join("reference-transaction"), "#!/bin/sh\nexit 1\n");
        #[cfg(unix)]
        let run = |args: &[&str]| -> bool {
            Command::new(&program)
                .current_dir(&repo)
                .env_clear()
                .env("PATH", "/usr/bin:/bin")
                .env("HOME", &dir)
                .env("GIT_CONFIG_GLOBAL", "/dev/null")
                .env("GIT_CONFIG_SYSTEM", "/dev/null")
                .env("GIT_CONFIG_NOSYSTEM", "1")
                .args(["-c", "user.name=Probe", "-c", "user.email=probe@example.com", "-c", "commit.gpgsign=false", "-c", "init.defaultBranch=main"])
                .args(args)
                .output()
                .is_ok_and(|out| out.status.success())
        };
        // A git of Windows is not given a path of its own: it finds its shell, which runs the hook, and the system's folders by the one it is started with.
        #[cfg(windows)]
        let run = |args: &[&str]| -> bool {
            let mut command = Command::new(&program);
            crate::testkit::git::hermetic(&mut command)
                .current_dir(&repo)
                .env("HOME", &dir)
                .args(["-c", "user.name=Probe", "-c", "user.email=probe@example.com", "-c", "commit.gpgsign=false", "-c", "init.defaultBranch=main"])
                .args(args)
                .output()
                .is_ok_and(|out| out.status.success())
        };
        let made = run(&["init", "-q"])
            && fs::write(repo.join("a.txt"), "one\n").is_ok()
            && run(&["add", "a.txt"])
            && run(&["commit", "-q", "-m", "one"])
            && run(&["branch", "other"])
            && run(&["checkout", "-q", "other"])
            && fs::write(repo.join("a.txt"), "two\n").is_ok()
            && run(&["commit", "-q", "-am", "two"])
            && run(&["checkout", "-q", "main"]);
        let hooks_path = format!("core.hooksPath={}", hooks.display());
        let stopped = made && !run(&["-c", &hooks_path, "checkout", "other", "--"]);
        let _ = fs::remove_dir_all(&dir);
        stopped
    })
}

fn his(state: &str, call: &str) -> Option<&'static str> {
    let asked = |table: &'static [(&str, &str, &str)]| table.iter().find(|(row, op, _)| *row == state && *op == call).map(|(_, _, why)| *why);
    asked(HIS).or_else(|| asked(HIS_WITH_NEW_GIT).filter(|_| git_asks_the_hook_for_head()))
}

/// A cell that is his to decide stays in the table with what it did; and a cell that was his and is fine now says so.
fn or_his(state: &str, call: &str, verdict: Result<(), String>) -> Result<(), String> {
    match (verdict, his(state, call)) {
        (Err(why), Some(reason)) => {
            eprintln!("HIS {state} | {call} | {reason}: {why}");
            Ok(())
        }
        (Ok(()), Some(reason)) => Err(format!("it is on the list of what is his ({reason}) and it is fine now: take it off the list")),
        (verdict, None) => verdict,
    }
}

const MARKS: [&str; 9] = ["MERGE_HEAD", "MERGE_MODE", "CHERRY_PICK_HEAD", "REVERT_HEAD", "rebase-merge", "rebase-apply", "BISECT_LOG", "BISECT_START", "sequencer"];

fn hash_of(bytes: &[u8]) -> u64 {
    use std::hash::{DefaultHasher, Hasher};
    let mut hasher = DefaultHasher::new();
    hasher.write(bytes);
    hasher.finish()
}

/// Every file under a folder but git's own, with what it holds (a link: where it leads; a file: its size, its mode and a hash of it).
fn files_of(dir: &Path, base: &Path, into: &mut BTreeMap<String, String>) {
    let Ok(entries) = fs::read_dir(dir) else { return };
    for entry in entries.flatten() {
        let path = entry.path();
        if entry.file_name() == ".git" {
            continue;
        }
        let name = path.strip_prefix(base).unwrap().display().to_string();
        let Ok(kind) = entry.file_type() else { continue };
        if kind.is_symlink() {
            into.insert(name, format!("-> {}", fs::read_link(&path).map(|to| to.display().to_string()).unwrap_or_default()));
        } else if kind.is_dir() {
            into.insert(format!("{name}/"), String::new());
            files_of(&path, base, into);
        } else if let Ok(bytes) = fs::read(&path) {
            #[cfg(unix)]
            let mode = fs::metadata(&path).map(|meta| std::os::unix::fs::PermissionsExt::mode(&meta.permissions())).unwrap_or(0);
            // All that a Windows file has of a mode is the attribute that says it may not be written (`os_fs::PermissionsExt`).
            #[cfg(windows)]
            let mode = fs::metadata(&path).map(|meta| crate::os_fs::PermissionsExt::mode(&meta.permissions())).unwrap_or(0);
            into.insert(name, format!("{} bytes, mode {mode:o}, {:x}", bytes.len(), hash_of(&bytes)));
        }
    }
}

/// The git folder's lock files, which a git that was ended in the middle leaves.
fn locks_of(dir: &Path, into: &mut Vec<String>, base: &Path) {
    let Ok(entries) = fs::read_dir(dir) else { return };
    for entry in entries.flatten() {
        let path = entry.path();
        let Ok(kind) = entry.file_type() else { continue };
        if kind.is_dir() {
            if entry.file_name() != "objects" {
                locks_of(&path, into, base);
            }
        } else if path.extension().is_some_and(|ext| ext == "lock") {
            into.push(path.strip_prefix(base).unwrap().display().to_string());
        }
    }
}

/// What a file, a link or a folder holds, in a line.
fn fingerprint(path: &Path) -> String {
    match fs::symlink_metadata(path) {
        Err(_) => "(missing)".to_string(),
        Ok(meta) if meta.is_dir() => {
            let mut inside = BTreeMap::new();
            files_of(path, path, &mut inside);
            format!("a folder of {} entries, {:x}", inside.len(), hash_of(format!("{inside:?}").as_bytes()))
        }
        Ok(meta) if meta.file_type().is_symlink() => format!("-> {}", fs::read_link(path).map(|to| to.display().to_string()).unwrap_or_default()),
        #[cfg(unix)]
        Ok(meta) => {
            let bytes = fs::read(path).unwrap_or_default();
            format!("{} bytes, mode {:o}, {:x}", bytes.len(), std::os::unix::fs::PermissionsExt::mode(&meta.permissions()), hash_of(&bytes))
        }
        #[cfg(windows)]
        Ok(meta) => {
            let bytes = fs::read(path).unwrap_or_default();
            format!("{} bytes, mode {:o}, {:x}", bytes.len(), crate::os_fs::PermissionsExt::mode(&meta.permissions()), hash_of(&bytes))
        }
    }
}

/// A hash of every byte of a world that git reads: the files in its git folders and beside them, the objects left out (they are what git answers FROM and a call
/// does not rewrite them; only `objects/info` can say another place to read them from), and the files of the project, which `files_of` hashes too. Where two
/// worlds have the same, git says the same in both. The files that `copy_world` rewrote to name the copy (`rebase_paths`) are read with the world's own path
/// taken out, so that a copy that nothing touched is the same as its world.
fn still_of(world: &Path, here: &str) -> u64 {
    fn walk(dir: &Path, base: &Path, here: &str, into: &mut Vec<(String, u64)>) {
        let Ok(entries) = fs::read_dir(dir) else { return };
        for entry in entries.flatten() {
            let path = entry.path();
            let Ok(kind) = entry.file_type() else { continue };
            let name = entry.file_name();
            let relative = path.strip_prefix(base).unwrap().display().to_string();
            if kind.is_symlink() {
                let leads = fs::read_link(&path).map(|to| to.display().to_string()).unwrap_or_default();
                into.push((relative, hash_of(leads.replace(here, "<world>").as_bytes())));
            } else if kind.is_dir() {
                if name == "objects" {
                    walk(&path.join("info"), base, here, into);
                } else {
                    into.push((format!("{relative}/"), 0));
                    walk(&path, base, here, into);
                }
            } else if let Ok(bytes) = fs::read(&path) {
                let rewritten = matches!(name.to_str(), Some("config" | "gitdir" | ".git" | "commondir"));
                // Git writes a place with `/` where a Windows place is spelled with `\`, and twice the `\` in a value of its config: the spellings that git wrote are read as the one that
                // `here` is in.
                #[cfg(windows)]
                let bytes = if rewritten {
                    String::from_utf8_lossy(&bytes).replace(&here.replace('\\', "\\\\"), here).replace(&here.replace('\\', "/"), here).into_bytes()
                } else {
                    bytes
                };
                let hash = if rewritten { hash_of(String::from_utf8_lossy(&bytes).replace(here, "<world>").as_bytes()) } else { hash_of(&bytes) };
                into.push((relative, hash));
            }
        }
    }
    let mut seen = Vec::new();
    walk(world, world, here, &mut seen);
    seen.sort();
    hash_of(format!("{seen:?}").as_bytes())
}

/// What a person would find of the state now, where git is asked only when something compares it with another snap (`Snap`). A world and its copies differ in
/// where they are, so the world's own path is not in what git says.
fn snap_later<'l>(lab: &'l Lab<'l>, world: &Path, built: &Built) -> Snap<'l> {
    let top = world.join(&built.top);
    let here = world.display().to_string();
    let mut files = BTreeMap::new();
    files_of(&top, &top, &mut files);
    let mut locks = Vec::new();
    // The git folder is the top's `.git` when that is a folder; where it is a file (a Worktree, a submodule) the folder it names is the project's
    // own to look at: not looked at here, its locks are what `ls-files` and `status` meet.
    if top.join(".git").is_dir() {
        locks_of(&top.join(".git"), &mut locks, &top);
    }
    locks.sort();
    let marks = if top.join(".git").is_dir() { MARKS.iter().filter(|name| top.join(".git").join(name).exists()).map(|name| name.to_string()).collect() } else { Vec::new() };
    let kept = built.keep.iter().map(|name| (name.clone(), fingerprint(&world.join(name)))).collect();
    let still = still_of(world, &here);
    Snap { lab, top, here, told: OnceCell::new(), still, marks, locks, files, kept }
}

/// The same, and what git says is asked now: for a snap that a call that is still to be made is compared with.
fn snap<'l>(lab: &'l Lab<'l>, world: &Path, built: &Built) -> Snap<'l> {
    let taken = snap_later(lab, world, built);
    taken.told();
    taken
}

// ---- a project with something to do in it ------------------------------------------------------------------------------------------

/// A world of the plainest sort: `repo` is on `main` with three commits, the last of which `origin` (a bare repository beside it) has not, a branch `other`
/// at the second, and the files `a.txt` (twelve lines), `b.txt` and `dir/c.txt`.
fn base(lab: &Lab) -> PathBuf {
    let world = lab.folder();
    let origin = lab.bare(&world, "origin");
    let repo = lab.init(&world, "repo");
    let twelve: String = (1..=12).map(|number| format!("a{number}\n")).collect();
    lab.write(&repo, "a.txt", &twelve);
    lab.write(&repo, "b.txt", "b1\nb2\nb3\n");
    lab.write(&repo, "dir/c.txt", "c1\n");
    lab.save(&repo, "one");
    lab.write(&repo, "a.txt", &twelve.replacen("a1\n", "a1 edited\n", 1));
    lab.save(&repo, "two");
    lab.git(&repo, &["remote", "add", "origin", &origin.display().to_string()]);
    lab.git(&repo, &["push", "-q", "-u", "origin", "main"]);
    lab.git(&repo, &["branch", "other"]);
    lab.write(&repo, "dir/c.txt", "c3\n");
    lab.save(&repo, "three");
    world
}

/// What a person has in the folder at the moment: two changes of `a.txt` that are not staged (two hunks), a change of `b.txt` that is, and a file
/// that git has not met. A file that is not there (a sparse checkout, a bare folder) is left out.
fn dirty(lab: &Lab, repo: &Path) {
    let edit = |file: &str, from: &str, to: &str| {
        if let Ok(text) = fs::read_to_string(repo.join(file)) {
            fs::write(repo.join(file), text.replacen(from, to, 1)).unwrap();
        }
    };
    edit("a.txt", "a2\n", "a2 changed\n");
    edit("a.txt", "a11\n", "a11 changed\n");
    edit("b.txt", "b2\n", "b2 staged\n");
    let _ = lab.raw(repo, &["add", "b.txt"]);
    lab.write(repo, "u.txt", "untracked\n");
}

/// A world of the plain sort, made again for a state to change, and the project in it.
fn plain_world(lab: &Lab, base: &Path) -> (PathBuf, PathBuf) {
    let world = lab.copy_world(base);
    let repo = world.join("repo");
    (world, repo)
}

// ---- what is asked ------------------------------------------------------------------------------------------------------------------

/// What a call said: what it did, or why it did not, in the words a window would show.
#[derive(Clone, Debug, PartialEq, Eq)]
enum Said {
    Done(String),
    Refused(String),
}

/// What of git's own speech a line of the window must not be made of: a person is told what happened, not what the plumbing could not find.
const JARGON: [&str; 9] = [
    "ambiguous argument",
    "bad revision",
    "unknown revision",
    "Needed a single revision",
    "invalid reference",
    "cannot lock ref",
    "not a valid",
    "pathspec",
    "unable to",
];

impl Said {
    fn line(&self) -> String {
        match self {
            Said::Done(done) => format!("ok: {done}"),
            Said::Refused(words) => {
                let jargon = JARGON.iter().any(|piece| words.contains(piece));
                format!("refused: {words}{}", if jargon { "   <JARGON>" } else { "" })
            }
        }
    }
}

/// A line of a few words of what a call gave back.
fn short(value: impl std::fmt::Debug) -> String {
    let text = format!("{value:?}");
    crate::graphemes::head(&text, 90).to_string()
}

/// A failure of a call, as the window and `--json` tell it. The error is a stated failure: it goes to JSON and comes back as itself.
fn refusal(error: Error) -> Said {
    let json = serde_json::to_string(&error).expect("an error is JSON");
    let back: Error = serde_json::from_str(&json).unwrap_or_else(|why| panic!("{json} does not come back as an error: {why}"));
    assert_eq!(back, error, "an error says what it is on the wire");
    Said::Refused(error.to_string())
}

fn said<T: std::fmt::Debug>(result: Result<T, Error>) -> Said {
    match result {
        Ok(done) => Said::Done(short(done)),
        Err(error) => refusal(error),
    }
}

/// What is wrong with the words of a failure, if anything: they are a line of the window, and what a person can read.
fn words_trouble(words: &str) -> Option<&'static str> {
    if words.trim().is_empty() {
        Some("no words")
    } else if words.contains('\n') {
        Some("more than a line")
    } else if words.contains("fatal:") || words.contains("(os error") || words.contains("\u{1b}[") {
        Some("git's raw words (`fatal:`, an `(os error N)`, or a colour code)")
    } else if words.chars().count() > 300 {
        Some("too long for a line")
    } else {
        None
    }
}

/// One operation of the window: its name, whether it only looks, and what it does in a folder. What it needs of the folder it finds by its names
/// (`a.txt` and `b.txt` are tracked, `u.txt` is new), and one that cannot be done there says so.
struct Op {
    name: &'static str,
    looks: bool,
    run: fn(&Path) -> Said,
}

/// The head of the first hunk of a file in a scope: what a person pressing `Stage` on it is naming.
fn first_head(root: &Path, file: &str, scope: Scope) -> String {
    hunks(root, file, scope).ok().and_then(|found| found.first().map(|hunk| hunk.head.clone())).unwrap_or_else(|| "@@ -1,3 +1,3 @@".to_string())
}

fn paths(names: &[&str]) -> Vec<String> {
    names.iter().map(|name| name.to_string()).collect()
}

fn ops() -> Vec<Op> {
    vec![
        Op { name: "status", looks: true, run: |root| said(status(root).map(|found| format!("{} files, {:?}", found.files.len(), found.branch.name))) },
        Op { name: "diff_unstaged", looks: true, run: |root| said(diff_in(root, None, Scope::Unstaged, 3).map(|text| text.len())) },
        Op { name: "diff_staged", looks: true, run: |root| said(diff_in(root, None, Scope::Staged, 3).map(|text| text.len())) },
        Op { name: "diff_head", looks: true, run: |root| said(diff_in(root, Some("a.txt"), Scope::Head, 3).map(|text| text.len())) },
        Op { name: "diff_branch_base", looks: true, run: |root| said(diff_in(root, None, Scope::BranchBase, 3).map(|text| text.len())) },
        Op { name: "hunks", looks: true, run: |root| said(hunks(root, "a.txt", Scope::Unstaged).map(|found| found.len())) },
        Op { name: "log", looks: true, run: |root| said(log(root, 5).map(|found| found.len())) },
        Op { name: "branches", looks: true, run: |root| said(branches(root).map(|found| found.len())) },
        Op { name: "graph", looks: true, run: |root| said(graph(root, "main").map(|found| found.rows.len())) },
        Op { name: "probe", looks: true, run: |root| said(probe(root, "main")) },
        Op { name: "branch_changes", looks: true, run: |root| said(branch_changes(root).map(|found| found.files.len())) },
        Op { name: "base_standing", looks: true, run: |root| said(base_standing(root)) },
        Op { name: "head_oid", looks: true, run: |root| said(head_oid(root).map(|oid| oid.len())) },
        Op { name: "head_message", looks: true, run: |root| said(head_message(root)) },
        Op { name: "author", looks: true, run: |root| said(author(root)) },
        Op { name: "stage", looks: false, run: |root| said(stage(root, &paths(&["u.txt", "a.txt"]))) },
        Op { name: "unstage", looks: false, run: |root| said(unstage(root, &paths(&["b.txt"]))) },
        Op { name: "stage_all", looks: false, run: |root| said(stage_all(root)) },
        Op { name: "unstage_all", looks: false, run: |root| said(unstage_all(root)) },
        Op { name: "stage_hunk", looks: false, run: |root| said(stage_hunk(root, "a.txt", &first_head(root, "a.txt", Scope::Unstaged))) },
        Op { name: "unstage_hunk", looks: false, run: |root| said(unstage_hunk(root, "b.txt", &first_head(root, "b.txt", Scope::Staged))) },
        Op { name: "revert_hunk", looks: false, run: |root| said(revert_hunk(root, "a.txt", &first_head(root, "a.txt", Scope::Unstaged))) },
        Op { name: "discard", looks: false, run: |root| said(discard(root, &paths(&["a.txt", "u.txt"]), true)) },
        Op { name: "discard_unasked", looks: false, run: |root| said(discard(root, &paths(&["a.txt"]), false)) },
        Op { name: "commit", looks: false, run: |root| said(commit(root, "a change", false).map(|oid| oid.len())) },
        Op { name: "commit_amend", looks: false, run: |root| said(commit(root, "a change again", true).map(|oid| oid.len())) },
        Op { name: "commit_paths", looks: false, run: |root| said(commit_paths(root, "only a", &paths(&["a.txt"])).map(|oid| oid.len())) },
        Op { name: "push", looks: false, run: |root| said(push(root, false).map(|pushed| pushed.up_to_date)) },
        Op { name: "push_first", looks: false, run: |root| said(push(root, true).map(|pushed| pushed.up_to_date)) },
        Op { name: "pull_ff_only", looks: false, run: |root| said(pull_ff_only(root).map(|pulled| pulled.up_to_date)) },
        Op { name: "switch", looks: false, run: |root| said(switch(root, "other")) },
        Op { name: "create_branch", looks: false, run: |root| said(create_branch(root, "fresh-branch")) },
        Op { name: "undo_last_commit", looks: false, run: |root| said(undo_last_commit(root).map(|undone| undone.short)) },
    ]
}

// ---- running a state through every operation --------------------------------------------------------------------------------------

/// How long a call may take in the test before it is a hang (a call has its own bound, which is longer for what a hook may do).
const HANG: Duration = Duration::from_secs(90);

/// Every operation in a state: the ones that look in the state itself (and nothing of it is changed by them all together), the ones that change in a
/// copy of it each. What each said is the line of the table; what must always be so is asserted.
struct Run<'a> {
    lab: &'a Lab<'a>,
    state: &'a str,
    built: &'a Built,
    matrix: RefCell<Matrix>,
    table: RefCell<Vec<(String, Said)>>,
}

impl<'a> Run<'a> {
    fn new(lab: &'a Lab<'a>, state: &'a str, built: &'a Built, matrix: Matrix) -> Run<'a> {
        Run { lab, state, built, matrix: RefCell::new(matrix), table: RefCell::new(Vec::new()) }
    }

    /// Every operation, in the order of `ops()`.
    fn all(&self) -> BTreeMap<&'static str, Said> {
        self.some(&ops().iter().map(|op| op.name).collect::<Vec<_>>())
    }

    /// The operations of these names.
    fn some(&self, names: &[&str]) -> BTreeMap<&'static str, Said> {
        let before = snap(self.lab, &self.built.world, self.built);
        let mut results = BTreeMap::new();
        for op in ops().into_iter().filter(|op| names.contains(&op.name)) {
            let said = if op.looks {
                self.cell(&op, &self.built.world, &before)
            } else {
                let copy = self.lab.copy_world(&self.built.world);
                self.cell(&op, &copy, &before)
            };
            results.insert(op.name, said);
        }
        // Everything that only looks, together, leaves the state as it was.
        if names.iter().any(|name| ops().iter().any(|op| op.name == *name && op.looks)) {
            let after = snap_later(self.lab, &self.built.world, self.built);
            assert!(after == before, "{}: looking changed the project: {}", self.state, what_differs(&before, &after));
        }
        results
    }

    /// One operation in a world (the state's own, or a copy of it): the cell of the matrix, and its line of the table.
    fn cell(&self, op: &Op, world: &Path, before: &Snap<'_>) -> Said {
        let root = world.join(&self.built.root);
        let said = RefCell::new(Said::Done(String::new()));
        self.matrix.borrow_mut().cell(op.name, 0, || {
            let began = Instant::now();
            let found = (op.run)(&root);
            // What it said is the table's, also when the cell fails on what the call did to the project.
            *said.borrow_mut() = found.clone();
            if began.elapsed() > HANG {
                return Err(format!("it took {:?}", began.elapsed()));
            }
            let after = snap_later(self.lab, world, self.built);
            let verdict = judge(op, &found, before, &after);
            // A cell that is his to decide stays in the table with what it did; and a cell that was his and is fine now says so.
            match (verdict, his(self.state, op.name)) {
                (Err(why), Some(reason)) => {
                    eprintln!("HIS {} | {} | {reason}: {why}", self.state, op.name);
                    Ok(())
                }
                (Ok(()), Some(reason)) => Err(format!("it is on the list of what is his ({reason}) and it is fine now: take it off the list")),
                (verdict, None) => verdict,
            }
        });
        let found = said.into_inner();
        eprintln!("CELL {} | {} | {}", self.state, op.name, found.line());
        self.table.borrow_mut().push((op.name.to_string(), found.clone()));
        found
    }

    fn end(self) {
        let matrix = self.matrix.into_inner();
        if let Err(panic) = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| matrix.end())) {
            let words = panic.downcast_ref::<String>().cloned().or_else(|| panic.downcast_ref::<&str>().map(|words| words.to_string())).unwrap_or_default();
            self.lab.failed.borrow_mut().push(words);
        }
    }
}

/// What of a project is the same after a call that asked the remote: where the remote's branches are, and how far ahead or behind this branch is, are what a
/// fetch moves, and a pull and a push have to fetch.
fn without(text: &str, needles: &[&str]) -> String {
    text.split(['\0', '\n']).filter(|line| !needles.iter().any(|needle| line.contains(needle))).collect::<Vec<_>>().join("\n")
}

/// Whether the project is as it was, for what the call is allowed to change: a call that asks the remote moves the remote's branches; `commit_paths` puts its
/// paths in the index before it commits them, and a commit that is refused leaves them there (what to do about that is his, `For him`: its path is `a.txt`).
fn is_as_it_was(op: &Op, before: &Snap<'_>, after: &Snap<'_>) -> bool {
    if before == after {
        return true;
    }
    let (before_told, after_told) = (before.told(), after.told());
    let rest = |snap: &Snap<'_>| (snap.told().head.clone(), snap.marks.clone(), snap.locks.clone(), snap.files.clone(), snap.kept.clone());
    if ASKS_THE_REMOTE.contains(&op.name) {
        let moved = ["refs/remotes/", "# branch.ab"];
        return without(&before_told.status, &moved) == without(&after_told.status, &moved)
            && without(&before_told.refs, &moved) == without(&after_told.refs, &moved)
            && before_told.index == after_told.index
            && rest(before) == rest(after);
    }
    if op.name == "commit_paths" {
        let its = ["a.txt"];
        return without(&before_told.status, &its) == without(&after_told.status, &its)
            && without(&before_told.index, &its) == without(&after_told.index, &its)
            && before_told.refs == after_told.refs
            && rest(before) == rest(after);
    }
    false
}

/// What a cell must keep, in the one place: `Ok` when the call, whatever it said, left the project as a person would want it.
fn judge(op: &Op, found: &Said, before: &Snap<'_>, after: &Snap<'_>) -> Result<(), String> {
    if after.kept != before.kept {
        return Err(format!("it touched what no call may touch: {:?} became {:?}", before.kept, after.kept));
    }
    match found {
        Said::Refused(words) => {
            if let Some(trouble) = words_trouble(words) {
                return Err(format!("the words of the refusal are {trouble}: {words:?}"));
            }
            if !is_as_it_was(op, before, after) {
                return Err(format!("it refused ({words}) and the project is not as it was: {}", what_differs(before, after)));
            }
        }
        Said::Done(_) if op.looks && !is_as_it_was(op, before, after) => {
            return Err(format!("it only looks and the project is not as it was: {}", what_differs(before, after)));
        }
        // A merge, a pick, a revert, a rebase or a bisect that is stopped in the middle is the person's to end: by a commit, or by leaving for
        // another branch (which is git's own way), and by nothing else that the window offers.
        Said::Done(_) if !MAY_END.contains(&op.name) && after.marks != before.marks => {
            return Err(format!("it said yes and ended what was stopped in the middle: {:?} became {:?}", before.marks, after.marks));
        }
        Said::Done(_) => {}
    }
    Ok(())
}

/// The first line, or the first entry of git's `-z` output, where two texts differ, each side cut short.
fn first_difference(before: &str, after: &str) -> String {
    let (mut left, mut right) = (before.split(['\0', '\n']), after.split(['\0', '\n']));
    loop {
        match (left.next(), right.next()) {
            (Some(one), Some(other)) if one == other => continue,
            (one, other) => {
                let cut = |line: Option<&str>| crate::graphemes::head(line.unwrap_or("(end of it)"), 110).to_string();
                return format!("{:?} became {:?}", cut(one), cut(other));
            }
        }
    }
}

/// What of two snaps is not the same, in a line.
fn what_differs(before: &Snap<'_>, after: &Snap<'_>) -> String {
    let mut parts = Vec::new();
    let (before_told, after_told) = (before.told(), after.told());
    if before_told.status != after_told.status {
        parts.push(format!("status: {}", first_difference(&before_told.status, &after_told.status)));
    }
    if before_told.index != after_told.index {
        parts.push(format!("the index: {}", first_difference(&before_told.index, &after_told.index)));
    }
    if before_told.head != after_told.head {
        parts.push(format!("HEAD: {}", first_difference(&before_told.head, &after_told.head)));
    }
    if before_told.refs != after_told.refs {
        parts.push(format!("refs: {}", first_difference(&before_told.refs, &after_told.refs)));
    }
    if before.marks != after.marks {
        parts.push(format!("stopped operations {:?} became {:?}", before.marks, after.marks));
    }
    if before.locks != after.locks {
        parts.push(format!("locks {:?} became {:?}", before.locks, after.locks));
    }
    if before.files != after.files {
        let changed: Vec<&String> = before.files.keys().chain(after.files.keys()).filter(|name| before.files.get(*name) != after.files.get(*name)).take(6).collect();
        parts.push(format!("files {changed:?}"));
    }
    parts.join("; ")
}

// ---- a test that is dealt into pieces ---------------------------------------------------------------------------------------------------

/// A test that asks many states is dealt into PIECES, each a test of its own, so that the gate can give them to different processes: a shard cannot end
/// before its longest test, and one test of fifteen states was the longest of the gate by minutes (`pack_gate_long_tests`). Every piece goes through the same
/// list of states in the same order and takes the ones that come to its turn, `parts` of them dealt out one after the other; only the states of a piece are
/// made. All the pieces of a test together ask exactly what the one test asked.
struct Pieces {
    part: usize,
    parts: usize,
    next: Cell<usize>,
}

impl Pieces {
    fn new(part: usize, parts: usize) -> Pieces {
        assert!(part < parts, "piece {part} of {parts} pieces");
        Pieces { part, parts, next: Cell::new(0) }
    }

    /// Whether the next state of the list is this piece's.
    fn mine(&self) -> bool {
        let at = self.next.get();
        self.next.set(at + 1);
        at % self.parts == self.part
    }
}

/// A state of a test that is dealt into pieces: its name, and how it is made, which only the piece that takes it does.
type Make<'a> = Box<dyn Fn() -> Built + 'a>;

fn state<'a>(name: &'static str, make: impl Fn() -> Built + 'a) -> (&'static str, Make<'a>) {
    (name, Box::new(make))
}

/// The tests of a driver that is dealt into `$parts` pieces: a test for each, that gives the driver its number. The numbers listed are checked when the program is
/// built to be 0 to `$parts` - 1, each once, so a piece that is typed twice or left out (and the states that it would have taken, unasked) is not a green run.
macro_rules! pieces {
    ($driver:ident, $parts:literal, $($name:ident: $part:literal),+ $(,)?) => {
        const _: () = {
            let listed = [$($part),+];
            assert!(listed.len() == $parts);
            let mut at = 0;
            while at < listed.len() {
                assert!(listed[at] == at);
                at += 1;
            }
        };
        $(
            #[test]
            fn $name() {
                $driver($part, $parts);
            }
        )+
    };
}

/// One state through every operation, and its table: what each operation said.
fn through(lab: &Lab, state: &str, built: &Built) -> BTreeMap<&'static str, Said> {
    let run = Run::new(lab, state, built, Matrix::new(state));
    let found = run.all();
    run.end();
    found
}

// ---- the states of the head ----------------------------------------------------------------------------------------------------------

/// Gives each of the plain world's two tracked files a change, as a person's work is.
fn plain_dirty(lab: &Lab, base: &Path) -> Built {
    let (world, repo) = plain_world(lab, base);
    dirty(lab, &repo);
    Built::plain(world)
}

fn unborn(lab: &Lab) -> Built {
    let world = lab.folder();
    let repo = lab.init(&world, "repo");
    let twelve: String = (1..=12).map(|number| format!("a{number}\n")).collect();
    lab.write(&repo, "a.txt", &twelve);
    lab.write(&repo, "b.txt", "b1\nb2\nb3\n");
    lab.git(&repo, &["add", "b.txt"]);
    lab.write(&repo, "u.txt", "untracked\n");
    Built::plain(world)
}

fn detached(lab: &Lab, base: &Path) -> Built {
    let (world, repo) = plain_world(lab, base);
    lab.git(&repo, &["checkout", "-q", "--detach", "HEAD"]);
    dirty(lab, &repo);
    Built::plain(world)
}

/// A branch that has a slash, letters that are not ASCII, or other marks in its name.
fn named_branch(lab: &Lab, base: &Path, name: &str) -> Built {
    let (world, repo) = plain_world(lab, base);
    lab.git(&repo, &["checkout", "-q", "-b", name]);
    dirty(lab, &repo);
    Built::plain(world)
}

fn the_heads(part: usize, parts: usize) {
    let Some(place) = Place::new(&format!("unhappy-heads-{part}")) else { return };
    let lab = Lab::new(&place);
    let plain = base(&lab);
    let pieces = Pieces::new(part, parts);
    if pieces.mine() {
        through(&lab, "plain", &plain_dirty(&lab, &plain));
    }
    if pieces.mine() {
        through(&lab, "unborn", &unborn(&lab));
    }
    if pieces.mine() {
        through(&lab, "detached", &detached(&lab, &plain));
    }
    if pieces.mine() {
        through(&lab, "branch_slash", &named_branch(&lab, &plain, "feature/deep/er"));
    }
    if pieces.mine() {
        through(&lab, "branch_unicode", &named_branch(&lab, &plain, "ветка-é-日本"));
    }
    if pieces.mine() {
        through(&lab, "branch_marks", &named_branch(&lab, &plain, "fix#12+v2%@home"));
    }
    lab.finish();
}

pieces!(
    the_heads,
    2,
    the_heads_a_project_can_be_on_are_each_asked_everything_part_1_of_2: 0,
    the_heads_a_project_can_be_on_are_each_asked_everything_part_2_of_2: 1,
);

// ---- the states of a stopped operation ---------------------------------------------------------------------------------------------

/// A branch `side`, made from the second commit, that changed `dir/c.txt` to something else than `main` did: it clashes with `main` there.
fn with_side(lab: &Lab, repo: &Path) {
    lab.git(repo, &["checkout", "-q", "-b", "side", "other"]);
    lab.write(repo, "dir/c.txt", "cS\n");
    lab.save(repo, "side change");
    lab.git(repo, &["checkout", "-q", "main"]);
}

fn merge_conflict(lab: &Lab, base: &Path) -> Built {
    let (world, repo) = plain_world(lab, base);
    with_side(lab, &repo);
    let out = lab.raw(&repo, &["merge", "side", "--no-edit"]);
    assert!(!out.status.success(), "the merge is to stop on a conflict");
    dirty(lab, &repo);
    Built::plain(world)
}

/// A merge that stopped for no clash: `--no-commit` waits for the person's message.
fn merge_waiting(lab: &Lab, base: &Path) -> Built {
    let (world, repo) = plain_world(lab, base);
    lab.git(&repo, &["checkout", "-q", "-b", "side", "other"]);
    lab.write(&repo, "side.txt", "from the side\n");
    lab.save(&repo, "side file");
    lab.git(&repo, &["checkout", "-q", "main"]);
    lab.git(&repo, &["merge", "--no-commit", "--no-ff", "side"]);
    dirty(lab, &repo);
    Built::plain(world)
}

fn rebase_conflict(lab: &Lab, base: &Path) -> Built {
    let (world, repo) = plain_world(lab, base);
    with_side(lab, &repo);
    lab.git(&repo, &["checkout", "-q", "side"]);
    let out = lab.raw(&repo, &["rebase", "main"]);
    assert!(!out.status.success(), "the rebase is to stop on a conflict");
    dirty(lab, &repo);
    Built::plain(world)
}

fn cherry_pick_conflict(lab: &Lab, base: &Path) -> Built {
    let (world, repo) = plain_world(lab, base);
    with_side(lab, &repo);
    let out = lab.raw(&repo, &["cherry-pick", "side"]);
    assert!(!out.status.success(), "the pick is to stop on a conflict");
    dirty(lab, &repo);
    Built::plain(world)
}

fn revert_conflict(lab: &Lab, base: &Path) -> Built {
    let (world, repo) = plain_world(lab, base);
    lab.write(&repo, "dir/c.txt", "c4\n");
    lab.save(&repo, "four");
    // The commit "three" is the one that made `c3`, and `c4` is on it now.
    let out = lab.raw(&repo, &["revert", "--no-edit", "HEAD~1"]);
    assert!(!out.status.success(), "the revert is to stop on a conflict");
    dirty(lab, &repo);
    Built::plain(world)
}

fn bisecting(lab: &Lab, base: &Path) -> Built {
    let (world, repo) = plain_world(lab, base);
    let first = lab.git(&repo, &["rev-list", "--max-parents=0", "HEAD"]);
    lab.git(&repo, &["bisect", "start"]);
    lab.git(&repo, &["bisect", "bad", "HEAD"]);
    lab.git(&repo, &["bisect", "good", first.trim()]);
    dirty(lab, &repo);
    Built::plain(world)
}

fn the_stops(part: usize, parts: usize) {
    let Some(place) = Place::new(&format!("unhappy-stops-{part}")) else { return };
    let lab = Lab::new(&place);
    let plain = base(&lab);
    let pieces = Pieces::new(part, parts);
    if pieces.mine() {
        through(&lab, "merge_conflict", &merge_conflict(&lab, &plain));
    }
    if pieces.mine() {
        through(&lab, "merge_waiting", &merge_waiting(&lab, &plain));
    }
    if pieces.mine() {
        through(&lab, "rebase_conflict", &rebase_conflict(&lab, &plain));
    }
    if pieces.mine() {
        through(&lab, "cherry_pick_conflict", &cherry_pick_conflict(&lab, &plain));
    }
    if pieces.mine() {
        through(&lab, "revert_conflict", &revert_conflict(&lab, &plain));
    }
    if pieces.mine() {
        through(&lab, "bisecting", &bisecting(&lab, &plain));
    }
    lab.finish();
}

pieces!(
    the_stops,
    2,
    the_stops_in_the_middle_of_a_merge_a_rebase_a_pick_or_a_revert_are_each_asked_everything_part_1_of_2: 0,
    the_stops_in_the_middle_of_a_merge_a_rebase_a_pick_or_a_revert_are_each_asked_everything_part_2_of_2: 1,
);

// ---- the states of a git that was ended in the middle ------------------------------------------------------------------------------

/// A lock file in the git folder, `age` old: what a git that was killed leaves where it was writing.
fn lock(lab: &Lab, base: &Path, name: &str, age: Duration) -> Built {
    let (world, repo) = plain_world(lab, base);
    dirty(lab, &repo);
    let file = repo.join(".git").join(name);
    fs::write(&file, "").unwrap();
    fs::File::options().write(true).open(&file).unwrap().set_modified(SystemTime::now() - age).unwrap();
    Built::plain(world)
}

fn the_locks(part: usize, parts: usize) {
    let Some(place) = Place::new(&format!("unhappy-locks-{part}")) else { return };
    let lab = Lab::new(&place);
    let plain = base(&lab);
    let hour = Duration::from_secs(3600);
    let pieces = Pieces::new(part, parts);
    if pieces.mine() {
        through(&lab, "index_lock_stale", &lock(&lab, &plain, "index.lock", hour));
    }
    if pieces.mine() {
        through(&lab, "index_lock_fresh", &lock(&lab, &plain, "index.lock", Duration::ZERO));
    }
    if pieces.mine() {
        through(&lab, "head_lock_stale", &lock(&lab, &plain, "HEAD.lock", hour));
    }
    if pieces.mine() {
        through(&lab, "branch_ref_lock_stale", &lock(&lab, &plain, "refs/heads/main.lock", hour));
    }
    if pieces.mine() {
        through(&lab, "config_lock_stale", &lock(&lab, &plain, "config.lock", hour));
    }
    if pieces.mine() {
        through(&lab, "packed_refs_lock_stale", &lock(&lab, &plain, "packed-refs.lock", hour));
    }
    lab.finish();
}

pieces!(
    the_locks,
    2,
    the_locks_that_a_git_which_was_ended_leaves_are_each_asked_everything_part_1_of_2: 0,
    the_locks_that_a_git_which_was_ended_leaves_are_each_asked_everything_part_2_of_2: 1,
);

// ---- the shapes of a project that are not a plain folder with a `.git` in it ---------------------------------------------------

/// What `git clone --depth 1` makes.
fn shallow(lab: &Lab, base: &Path) -> Built {
    let (world, _) = plain_world(lab, base);
    let origin = world.join("origin");
    #[cfg(unix)]
    lab.git(&world, &["clone", "-q", "--depth", "1", &format!("file://{}", origin.display()), "shallow"]);
    // The address of a file on Windows has a third `/` before the letter of the disk, and the places inside it are spelled with `/`.
    #[cfg(windows)]
    lab.git(&world, &["clone", "-q", "--depth", "1", &format!("file:///{}", slashed(&origin)), "shallow"]);
    dirty(lab, &world.join("shallow"));
    Built::new(world, "shallow", "shallow")
}

/// A Worktree that `git worktree add` made, whose `.git` is a file.
fn linked(lab: &Lab, base: &Path) -> (PathBuf, PathBuf) {
    let (world, repo) = plain_world(lab, base);
    lab.git(&repo, &["worktree", "add", "-q", "-b", "linked", "../linked"]);
    let linked = world.join("linked");
    dirty(lab, &linked);
    (world, linked)
}

fn linked_worktree(lab: &Lab, base: &Path) -> Built {
    Built::new(linked(lab, base).0, "linked", "linked")
}

/// The Worktree after the folder of its main repository was moved: its `.git` names a folder that is not there.
fn orphan_moved(lab: &Lab, base: &Path) -> Built {
    let (world, _) = linked(lab, base);
    fs::rename(world.join("repo"), world.join("repo-moved")).unwrap();
    Built::new(world, "linked", "linked")
}

fn orphan_deleted(lab: &Lab, base: &Path) -> Built {
    let (world, _) = linked(lab, base);
    fs::remove_dir_all(world.join("repo")).unwrap();
    Built::new(world, "linked", "linked")
}

fn bare(lab: &Lab, base: &Path) -> Built {
    let (world, _) = plain_world(lab, base);
    Built::new(world, "origin", "origin")
}

/// The folder a person's terminal can be in when it is inside the git folder.
fn inside_git(lab: &Lab, base: &Path) -> Built {
    let (world, repo) = plain_world(lab, base);
    dirty(lab, &repo);
    Built::new(world, "repo", "repo/.git")
}

/// A project with a submodule, which has moved on, has a changed file, and a file that git has not met.
fn submodule_dirty(lab: &Lab, base: &Path) -> Built {
    let (world, repo) = plain_world(lab, base);
    let lib = lab.init(&world, "lib");
    lab.write(&lib, "x.txt", "x1\n");
    lab.save(&lib, "lib one");
    lab.git(&repo, &["-c", "protocol.file.allow=always", "submodule", "add", "-q", &lib.display().to_string(), "lib"]);
    lab.save(&repo, "add lib");
    lab.write(&repo.join("lib"), "x.txt", "x2\n");
    lab.write(&repo.join("lib"), "new.txt", "new\n");
    dirty(lab, &repo);
    Built::plain(world)
}

/// A clone of a project that has a submodule, where the submodule's folder is empty and was never set up.
fn submodule_uninitialised(lab: &Lab, base: &Path) -> Built {
    let (world, repo) = plain_world(lab, base);
    let lib = lab.init(&world, "lib");
    lab.write(&lib, "x.txt", "x1\n");
    lab.save(&lib, "lib one");
    lab.git(&repo, &["-c", "protocol.file.allow=always", "submodule", "add", "-q", &lib.display().to_string(), "lib"]);
    lab.save(&repo, "add lib");
    lab.git(&world, &["clone", "-q", &repo.display().to_string(), "clone"]);
    dirty(lab, &world.join("clone"));
    Built::new(world, "clone", "clone")
}

/// A sparse checkout that holds `dir/` only: `a.txt` and `b.txt` are in the index and not in the folder.
fn sparse(lab: &Lab, base: &Path) -> Built {
    let (world, repo) = plain_world(lab, base);
    lab.git(&repo, &["sparse-checkout", "set", "--no-cone", "/dir/"]);
    dirty(lab, &repo);
    Built::plain(world)
}

/// A project whose git folder is somewhere else (`git clone --separate-git-dir`), so its `.git` is a file.
fn separate_git_dir(lab: &Lab, base: &Path) -> Built {
    let (world, _) = plain_world(lab, base);
    let origin = world.join("origin");
    lab.git(&world, &["clone", "-q", "--separate-git-dir", "apart.git", &origin.display().to_string(), "apart"]);
    dirty(lab, &world.join("apart"));
    Built::new(world, "apart", "apart")
}

/// A `core.worktree` that names where the files are (here, the folder itself, which is what some tools write).
fn core_worktree_same(lab: &Lab, base: &Path) -> Built {
    let (world, repo) = plain_world(lab, base);
    lab.git(&repo, &["config", "core.worktree", ".."]);
    dirty(lab, &repo);
    Built::plain(world)
}

/// A `core.worktree` that names a folder that is not there.
fn core_worktree_missing(lab: &Lab, base: &Path) -> Built {
    let (world, repo) = plain_world(lab, base);
    dirty(lab, &repo);
    lab.git(&repo, &["config", "core.worktree", "../nowhere"]);
    Built::plain(world)
}

fn the_shapes(part: usize, parts: usize) {
    let Some(place) = Place::new(&format!("unhappy-shapes-{part}")) else { return };
    let lab = Lab::new(&place);
    let plain = base(&lab);
    let pieces = Pieces::new(part, parts);
    if pieces.mine() {
        through(&lab, "shallow", &shallow(&lab, &plain));
    }
    if pieces.mine() {
        through(&lab, "linked_worktree", &linked_worktree(&lab, &plain));
    }
    if pieces.mine() {
        through(&lab, "orphan_moved", &orphan_moved(&lab, &plain));
    }
    if pieces.mine() {
        through(&lab, "orphan_deleted", &orphan_deleted(&lab, &plain));
    }
    if pieces.mine() {
        through(&lab, "bare", &bare(&lab, &plain));
    }
    if pieces.mine() {
        through(&lab, "inside_git", &inside_git(&lab, &plain));
    }
    if pieces.mine() {
        through(&lab, "submodule_dirty", &submodule_dirty(&lab, &plain));
    }
    if pieces.mine() {
        through(&lab, "submodule_uninitialised", &submodule_uninitialised(&lab, &plain));
    }
    if pieces.mine() {
        through(&lab, "sparse", &sparse(&lab, &plain));
    }
    if pieces.mine() {
        through(&lab, "separate_git_dir", &separate_git_dir(&lab, &plain));
    }
    if pieces.mine() {
        through(&lab, "core_worktree_same", &core_worktree_same(&lab, &plain));
    }
    if pieces.mine() {
        through(&lab, "core_worktree_missing", &core_worktree_missing(&lab, &plain));
    }
    lab.finish();
}

pieces!(
    the_shapes,
    4,
    the_shapes_of_a_project_that_are_not_a_plain_folder_are_each_asked_everything_part_1_of_4: 0,
    the_shapes_of_a_project_that_are_not_a_plain_folder_are_each_asked_everything_part_2_of_4: 1,
    the_shapes_of_a_project_that_are_not_a_plain_folder_are_each_asked_everything_part_3_of_4: 2,
    the_shapes_of_a_project_that_are_not_a_plain_folder_are_each_asked_everything_part_4_of_4: 3,
);

// ---- the types of what is in the folder ---------------------------------------------------------------------------------------------

/// A file that was staged with a change and is now a folder.
fn file_became_folder(lab: &Lab, base: &Path) -> Built {
    let (world, repo) = plain_world(lab, base);
    dirty(lab, &repo);
    fs::remove_file(repo.join("b.txt")).unwrap();
    lab.write(&repo, "b.txt/inner.txt", "inner\n");
    Built::plain(world)
}

/// A folder of the project that is now a file.
fn folder_became_file(lab: &Lab, base: &Path) -> Built {
    let (world, repo) = plain_world(lab, base);
    dirty(lab, &repo);
    fs::remove_dir_all(repo.join("dir")).unwrap();
    lab.write(&repo, "dir", "now a file\n");
    Built::plain(world)
}

/// A link that is in the project and leads out of it, a link that is not in it yet and leads to a folder out of it, and one that leads nowhere. What
/// they lead to is what no call may touch.
fn links(lab: &Lab, base: &Path) -> Built {
    let (world, repo) = plain_world(lab, base);
    let outside = world.join("outside");
    fs::create_dir_all(outside.join("inner")).unwrap();
    fs::write(outside.join("precious.txt"), "not the project's\n").unwrap();
    fs::write(outside.join("inner/more.txt"), "not the project's either\n").unwrap();
    crate::os_fs::symlink(outside.join("precious.txt"), repo.join("tracked-link")).unwrap();
    lab.save(&repo, "a link");
    fs::remove_file(repo.join("tracked-link")).unwrap();
    crate::os_fs::symlink(outside.join("inner"), repo.join("tracked-link")).unwrap();
    crate::os_fs::symlink(&outside, repo.join("folder-link")).unwrap();
    crate::os_fs::symlink("nowhere-at-all", repo.join("dangling-link")).unwrap();
    dirty(lab, &repo);
    Built::plain(world).keeping(&["outside"])
}

/// Files that the ignore rules leave out: what a person keeps there (a `.env`, a build) is not git's to touch.
fn ignored(lab: &Lab, base: &Path) -> Built {
    let (world, repo) = plain_world(lab, base);
    lab.write(&repo, ".gitignore", "ignored/\n*.log\n");
    lab.save(&repo, "ignore rules");
    lab.write(&repo, "ignored/secret.env", "KEY=value\n");
    lab.write(&repo, "x.log", "a log\n");
    lab.write(&repo, "dir/deep.log", "a log in a folder that git knows\n");
    dirty(lab, &repo);
    Built::plain(world).keeping(&["repo/ignored", "repo/x.log", "repo/dir/deep.log"])
}

/// A project whose commit has two names that differ in their case only. Where the disk does not tell them apart (the default of a Mac) one file is
/// both of them.
fn case_pair(lab: &Lab, base: &Path) -> Built {
    let (world, repo) = plain_world(lab, base);
    let (one, two) = (world.join("blob-one"), world.join("blob-two"));
    fs::write(&one, "upper\n").unwrap();
    fs::write(&two, "lower\n").unwrap();
    let (upper, lower) = (lab.git(&repo, &["hash-object", "-w", &one.display().to_string()]), lab.git(&repo, &["hash-object", "-w", &two.display().to_string()]));
    lab.git(&repo, &["update-index", "--add", "--cacheinfo", &format!("100644,{upper},Case.txt")]);
    lab.git(&repo, &["update-index", "--add", "--cacheinfo", &format!("100644,{lower},case.txt")]);
    lab.git(&repo, &["commit", "-q", "-m", "two names that differ in case"]);
    lab.git(&repo, &["reset", "-q", "--hard"]);
    dirty(lab, &repo);
    let hide = |name: &str| fs::write(repo.join(name), "changed in the folder\n").unwrap();
    hide("Case.txt");
    Built::plain(world)
}

/// A file whose only change is that it can be run now.
#[cfg(unix)]
fn mode_only(lab: &Lab, base: &Path) -> Built {
    let (world, repo) = plain_world(lab, base);
    lab.write(&repo, "run.sh", "echo hi\n");
    lab.save(&repo, "a script");
    fs::set_permissions(repo.join("run.sh"), std::os::unix::fs::PermissionsExt::from_mode(0o755)).unwrap();
    dirty(lab, &repo);
    Built::plain(world)
}

fn the_types(part: usize, parts: usize) {
    let Some(place) = Place::new(&format!("unhappy-types-{part}")) else { return };
    let lab = Lab::new(&place);
    let plain = base(&lab);
    let pieces = Pieces::new(part, parts);
    if pieces.mine() {
        through(&lab, "file_became_folder", &file_became_folder(&lab, &plain));
    }
    if pieces.mine() {
        through(&lab, "folder_became_file", &folder_became_file(&lab, &plain));
    }
    #[cfg(unix)]
    if pieces.mine() {
        through(&lab, "links", &links(&lab, &plain));
    }
    #[cfg(windows)]
    if pieces.mine() && may_link(&lab) {
        through(&lab, "links", &links(&lab, &plain));
    }
    if pieces.mine() {
        through(&lab, "ignored", &ignored(&lab, &plain));
    }
    if pieces.mine() {
        through(&lab, "case_pair", &case_pair(&lab, &plain));
    }
    // A mode that is the only change of a file is a Unix state: a Windows file has no mode to change (`mode_only`).
    #[cfg(unix)]
    if pieces.mine() {
        through(&lab, "mode_only", &mode_only(&lab, &plain));
    }
    lab.finish();
}

/// Whether this account may make a symbolic link. A Windows without Developer Mode, run by someone who is no administrator, refuses with error 1314, and the state of
/// links is then left out with one line that says so, as the tests of the window that need a link do (`testkit::links`, which only the builds of the window have).
#[cfg(windows)]
fn may_link(lab: &Lab) -> bool {
    let (probe, link) = (lab.place.dir.join("link-probe"), lab.place.dir.join("link-probe-link"));
    fs::write(&probe, "x").unwrap();
    let refused = crate::os_fs::symlink(&probe, &link).is_err_and(|error| error.kind() == std::io::ErrorKind::PermissionDenied);
    let _ = fs::remove_file(&link);
    let _ = fs::remove_file(&probe);
    if refused {
        eprintln!("SKIPPED: the state `links` needs a symbolic link and this machine refuses one (Windows makes a link only with Developer Mode on or as an administrator)");
    }
    !refused
}

/// Whether a state of `every_state` can be made on this machine: each of them, but `links` where the account may make no symbolic link (`may_link`, which says so).
fn can_be_made(lab: &Lab, state: &str) -> bool {
    #[cfg(unix)]
    {
        let _ = (lab, state);
        true
    }
    #[cfg(windows)]
    {
        state != "links" || may_link(lab)
    }
}

pieces!(
    the_types,
    2,
    the_types_of_what_is_in_the_folder_are_each_asked_everything_part_1_of_2: 0,
    the_types_of_what_is_in_the_folder_are_each_asked_everything_part_2_of_2: 1,
);

// ---- the names of files ---------------------------------------------------------------------------------------------------------

/// Names that a shell, a pathspec, a table or the header of a diff may take for something else, and that a disk of a Mac holds.
fn odd_names() -> Vec<String> {
    vec![
        "with space.txt".to_string(),
        "quo\"te.txt".to_string(),
        "back\\slash.txt".to_string(),
        "new\nline.txt".to_string(),
        "-dash.txt".to_string(),
        "tab\there.txt".to_string(),
        format!("{}.txt", "x".repeat(246)),
        "e\u{301}.txt".to_string(),
        "\u{65e5}\u{672c}\u{8a9e}.txt".to_string(),
        "\u{1f44d}\u{1f3fd}.txt".to_string(),
        "#hash.txt".to_string(),
        "[brackets].txt".to_string(),
        "*star.txt".to_string(),
        "?question.txt".to_string(),
        ":colon.txt".to_string(),
        "!bang.txt".to_string(),
        " leading-space.txt".to_string(),
        "trailing-space .txt".to_string(),
        "a b/c d.txt".to_string(),
        "'single'.txt".to_string(),
        "$dollar`tick`.txt".to_string(),
    ]
}

/// The names of `odd_names` that a Windows project can hold. A disk of Windows refuses some of them (`"`, `\`, `*`, `?`, `:`, a line break, a tab), and git there stops at a
/// path of 260 letters, which the name of 250 is past in any place.
#[cfg(windows)]
fn held_by_windows(names: Vec<String>) -> Vec<String> {
    names.into_iter().filter(|name| name.len() < 100 && !name.chars().any(|letter| letter.is_control() || "\"\\*?:<>|".contains(letter))).collect()
}

/// A project with a committed file of each odd name, each changed after the commit, and a new file of each name as well (put under `u-`).
fn named_files(lab: &Lab, base: &Path) -> Built {
    let (world, repo) = plain_world(lab, base);
    let names = odd_names();
    #[cfg(windows)]
    let names = held_by_windows(names);
    // Twelve lines, and the second and the eleventh changed: further apart than twice git's three lines of context, so two hunks.
    let lines = |changed: bool| -> String { (1..=12).map(|number| if changed && (number == 2 || number == 11) { format!("line {number} changed\n") } else { format!("line {number}\n") }).collect() };
    for name in &names {
        lab.write(&repo, name, &lines(false));
    }
    lab.save(&repo, "odd names");
    for name in &names {
        lab.write(&repo, name, &lines(true));
        lab.write(&repo, &format!("u-{name}"), "new\n");
    }
    Built::plain(world)
}

type Shown = BTreeMap<String, (Option<Kind>, Option<Kind>, bool)>;

/// What the window is told of the files of a folder: for each path how the index and the folder differ, and whether git knows it.
fn shown(root: &Path) -> Result<Shown, String> {
    let found = status(root).map_err(|error| error.to_string())?;
    Ok(found.files.into_iter().map(|file| (file.path, (file.index, file.worktree, file.untracked))).collect())
}

fn is_of(path: &str, name: &str) -> bool {
    path == name || (name.ends_with('/') && path.starts_with(name))
}

fn others(all: &Shown, name: &str) -> Shown {
    all.iter().filter(|(path, _)| !is_of(path, name)).map(|(path, value)| (path.clone(), *value)).collect()
}

/// What a call with a file's own name is held to: its answer, what the window was told of the folder before and after it, and the file's name.
type Expectation<'a> = dyn Fn(Result<(), Error>, &Shown, &Shown, &str) -> Result<(), String> + 'a;

/// A call with a file's own name, on a copy: what it answers and what the window is told of the folder after it, against what it was told before.
struct OneName<'a> {
    lab: &'a Lab<'a>,
    built: &'a Built,
    file: &'a File,
}

impl OneName<'_> {
    fn cell(&self, matrix: &mut Matrix, label: &str, setup: &dyn Fn(&Path), act: &dyn Fn(&Path) -> Result<(), Error>, expect: &Expectation<'_>) {
        let copy = self.lab.copy_world(&self.built.world);
        let root = copy.join(&self.built.root);
        setup(&root);
        let name = self.file.path.clone();
        matrix.cell(&format!("{label} {name:?}"), 0, || {
            let before = shown(&root)?;
            let answer = act(&root);
            let after = shown(&root)?;
            if let Err(error) = &answer
                && let Some(trouble) = words_trouble(&error.to_string())
            {
                return Err(format!("the words of the refusal are {trouble}: {error}"));
            }
            expect(answer, &before, &after, &name)
        });
    }
}

fn staged_whole(entries: &Shown, name: &str) -> bool {
    let mine: Vec<_> = entries.iter().filter(|(path, _)| is_of(path, name)).collect();
    !mine.is_empty() && mine.iter().all(|(_, (index, worktree, untracked))| index.is_some() && worktree.is_none() && !untracked)
}

fn not_staged(entries: &Shown, name: &str) -> bool {
    entries.iter().filter(|(path, _)| is_of(path, name)).all(|(_, (index, _, _))| index.is_none())
}

fn gone(entries: &Shown, name: &str) -> bool {
    !entries.keys().any(|path| is_of(path, name))
}

/// What each call does for a file by the name that `status` gave it: the file it was asked about and no other.
fn names_one_by_one(lab: &Lab, built: &Built, matrix: &mut Matrix, pieces: &Pieces) {
    let top = built.world.join(&built.top);
    let files = status(&top).unwrap().files;
    #[cfg(unix)]
    assert!(files.len() >= 2 * odd_names().len(), "the names are all in the status: {}", files.len());
    #[cfg(windows)]
    assert!(files.len() >= 2 * held_by_windows(odd_names()).len(), "the names are all in the status: {}", files.len());
    for file in &files {
        // The files are dealt out one by one: each is asked by itself, in the one world that has them all.
        if !pieces.mine() {
            continue;
        }
        let one = OneName { lab, built, file };
        let tracked = !file.untracked;
        let hunks_refused = !plain_name(&file.path);
        let nothing = |_: &Path| {};
        let stage_everything = |root: &Path| {
            lab.git(root, &["add", "-A"]);
        };
        let same_others = |before: &Shown, after: &Shown, name: &str| -> Result<(), String> {
            if others(before, name) == others(after, name) { Ok(()) } else { Err("it changed a file that it was not asked about".to_string()) }
        };
        one.cell(
            matrix,
            "stage",
            &nothing,
            &|root| stage(root, &file.here()),
            &|answer, before, after, name| {
                answer.map_err(|error| error.to_string())?;
                same_others(before, after, name)?;
                if staged_whole(after, name) { Ok(()) } else { Err(format!("it is not staged whole: {:?}", after.iter().filter(|(path, _)| is_of(path, name)).collect::<Vec<_>>())) }
            },
        );
        one.cell(
            matrix,
            "unstage",
            &stage_everything,
            &|root| unstage(root, &file.paths()),
            &|answer, before, after, name| {
                answer.map_err(|error| error.to_string())?;
                same_others(before, after, name)?;
                if not_staged(after, name) { Ok(()) } else { Err("it is still staged".to_string()) }
            },
        );
        one.cell(
            matrix,
            "discard",
            &nothing,
            &|root| discard(root, &file.here(), true),
            &|answer, before, after, name| {
                answer.map_err(|error| error.to_string())?;
                same_others(before, after, name)?;
                if gone(after, name) { Ok(()) } else { Err("it is still there".to_string()) }
            },
        );
        one.cell(
            matrix,
            "commit_paths",
            &nothing,
            &|root| commit_paths(root, "only this one", &file.here()).map(|_| ()),
            &|answer, before, after, name| {
                answer.map_err(|error| error.to_string())?;
                same_others(before, after, name)?;
                if gone(after, name) { Ok(()) } else { Err("it is still changed after it was committed".to_string()) }
            },
        );
        if !tracked {
            continue;
        }
        // The name as the window gives it to a call (`./-dash.txt` for a name that begins with a dash), which is the one way git is not mistaken.
        let named = file.here().remove(0);
        let first_head = |root: &Path, scope: Scope| hunks(root, &named, scope).ok().and_then(|found| found.first().map(|hunk| hunk.head.clone())).unwrap_or_default();
        one.cell(
            matrix,
            "stage_hunk",
            &nothing,
            &|root| stage_hunk(root, &named, &first_head(root, Scope::Unstaged)),
            &|answer, before, after, name| {
                same_others(before, after, name)?;
                match (answer, hunks_refused) {
                    (Err(Error::BadPath { .. }), true) => Ok(()),
                    (Ok(()), false) => {
                        // Two hunks: the first is staged, the second is not.
                        let mine: Vec<_> = after.iter().filter(|(path, _)| is_of(path, name)).collect();
                        if mine.iter().all(|(_, (index, worktree, _))| index.is_some() && worktree.is_some()) { Ok(()) } else { Err(format!("one hunk of two is not staged and the other left: {mine:?}")) }
                    }
                    (answer, refused) => Err(format!("answered {answer:?} where the name is {}", if refused { "one that hunks are refused for" } else { "plain" })),
                }
            },
        );
        one.cell(
            matrix,
            "unstage_hunk",
            &stage_everything,
            &|root| unstage_hunk(root, &named, &first_head(root, Scope::Staged)),
            &|answer, before, after, name| {
                same_others(before, after, name)?;
                match (answer, hunks_refused) {
                    (Err(Error::BadPath { .. }), true) => Ok(()),
                    (Ok(()), false) => {
                        let mine: Vec<_> = after.iter().filter(|(path, _)| is_of(path, name)).collect();
                        if mine.iter().all(|(_, (index, worktree, _))| index.is_some() && worktree.is_some()) { Ok(()) } else { Err(format!("one hunk of two is not taken out and the other left: {mine:?}")) }
                    }
                    (answer, refused) => Err(format!("answered {answer:?} where the name is {}", if refused { "one that hunks are refused for" } else { "plain" })),
                }
            },
        );
        one.cell(
            matrix,
            "revert_hunk",
            &nothing,
            &|root| revert_hunk(root, &named, &first_head(root, Scope::Unstaged)),
            &|answer, before, after, name| {
                same_others(before, after, name)?;
                match (answer, hunks_refused) {
                    (Err(Error::BadPath { .. }), true) => Ok(()),
                    (Ok(()), false) => {
                        let mine: Vec<_> = after.iter().filter(|(path, _)| is_of(path, name)).collect();
                        if mine.len() == 1 && mine[0].1.1.is_some() { Ok(()) } else { Err(format!("one hunk of two is not reverted and the other left: {mine:?}")) }
                    }
                    (answer, refused) => Err(format!("answered {answer:?} where the name is {}", if refused { "one that hunks are refused for" } else { "plain" })),
                }
            },
        );
    }
}

fn the_names(part: usize, parts: usize) {
    let Some(place) = Place::new(&format!("unhappy-names-{part}")) else { return };
    let lab = Lab::new(&place);
    let plain = base(&lab);
    let built = named_files(&lab, &plain);
    let mut matrix = Matrix::new("names");
    names_one_by_one(&lab, &built, &mut matrix, &Pieces::new(part, parts));
    matrix.end();
}

pieces!(
    the_names,
    4,
    a_file_is_named_to_git_as_the_file_that_it_is_whatever_its_name_part_1_of_4: 0,
    a_file_is_named_to_git_as_the_file_that_it_is_whatever_its_name_part_2_of_4: 1,
    a_file_is_named_to_git_as_the_file_that_it_is_whatever_its_name_part_3_of_4: 2,
    a_file_is_named_to_git_as_the_file_that_it_is_whatever_its_name_part_4_of_4: 3,
);

// ---- what is more than a call keeps -------------------------------------------------------------------------------------------------

/// The bytes of a file as the index has it.
fn staged_bytes(lab: &Lab, root: &Path, name: &str) -> Vec<u8> {
    lab.raw(root, &["cat-file", "blob", &format!(":0:{name}")]).stdout
}

#[test]
fn a_hunk_that_the_cut_of_a_long_diff_ends_in_is_never_applied_in_part() {
    let Some(place) = Place::new("unhappy-cut") else { return };
    let lab = Lab::new(&place);
    let world = lab.folder();
    let repo = lab.init(&world, "repo");
    // One hunk of 300,000 lines, which is some 9 MB of diff: more than the 4 MiB that a call keeps of what git says.
    let rows = 150_000;
    let old: String = (1..=rows).map(|row| format!("row {row:06} of a long table\n")).collect();
    let new: String = (1..=rows).map(|row| format!("row {row:06} of a long table, changed\n")).collect();
    lab.write(&repo, "big.txt", &old);
    lab.save(&repo, "the table");
    lab.write(&repo, "big.txt", &new);
    let text = diff_in(&repo, Some("big.txt"), Scope::Unstaged, 3).unwrap();
    assert!(text.len() >= MOST - 1024 && text.len() <= MOST + 1024, "the diff is cut at what a call keeps: {} bytes", text.len());
    let head = hunks(&repo, "big.txt", Scope::Unstaged).unwrap().first().map(|hunk| hunk.head.clone()).expect("the one hunk is read");
    // What a call reads of git is cut at 4 MiB, and so is what a test reads through it: the blobs are told apart by their names (hashes) and sizes.
    let (old_oid, new_oid) = (lab.git(&repo, &["rev-parse", "HEAD:big.txt"]), lab.git(&repo, &["hash-object", "big.txt"]));
    let index_blob = |root: &Path| (lab.git(root, &["rev-parse", ":0:big.txt"]), lab.git(root, &["cat-file", "-s", ":0:big.txt"]));
    let (old, new) = (old.into_bytes(), new.into_bytes());
    let mut matrix = Matrix::new("cut diff");

    let copy = lab.copy_world(&world);
    let repo_copy = copy.join("repo");
    matrix.cell("stage_hunk", 0, || {
        let answer = stage_hunk(&repo_copy, "big.txt", &head);
        let (staged, size) = index_blob(&repo_copy);
        eprintln!("CUT stage_hunk: {answer:?}, and the index holds {size} bytes (it held {}, and the file is {})", old.len(), new.len());
        match answer {
            Ok(()) if staged == new_oid => Ok(()),
            Ok(()) => Err(format!("it said yes and the index holds {size} bytes of a file of {} (the hunk, in part)", new.len())),
            Err(_) if staged == old_oid => Ok(()),
            Err(error) => Err(format!("it said no ({error}) and the index changed")),
        }
    });

    let copy = lab.copy_world(&world);
    let repo_copy = copy.join("repo");
    matrix.cell("revert_hunk", 0, || {
        let answer = revert_hunk(&repo_copy, "big.txt", &head);
        let now = fs::read(repo_copy.join("big.txt")).unwrap();
        match answer {
            Ok(()) if now == old => Ok(()),
            Ok(()) => Err(format!("it said yes and the file has {} bytes, of {} that it was and {} that it should be (the hunk, in part)", now.len(), new.len(), old.len())),
            Err(_) if now == new => Ok(()),
            Err(error) => Err(format!("it said no ({error}) and the file changed")),
        }
    });

    let copy = lab.copy_world(&world);
    let repo_copy = copy.join("repo");
    lab.git(&repo_copy, &["add", "big.txt"]);
    matrix.cell("unstage_hunk", 0, || {
        let answer = unstage_hunk(&repo_copy, "big.txt", &head);
        let (staged, size) = index_blob(&repo_copy);
        eprintln!("CUT unstage_hunk: {answer:?}, and the index holds {size} bytes (it held {}, and should hold {})", new.len(), old.len());
        match answer {
            Ok(()) if staged == old_oid => Ok(()),
            Ok(()) => Err(format!("it said yes and the index holds {size} bytes, of {} that it was and {} that it should be (the hunk, in part)", new.len(), old.len())),
            Err(_) if staged == new_oid => Ok(()),
            Err(error) => Err(format!("it said no ({error}) and the index changed")),
        }
    });
    matrix.end();
}

/// Eight thousand new files are two and a half times what the status lists (`MOST_FILES`), which is what the cut needs; the pure count of
/// twenty thousand is in `gitops::tests` (the table with `20_000` in it, no disk). The count was twenty thousand on the real disk until the
/// macOS job of CI, on the Mac mini that also runs other jobs (the runner is at nice 10), took more than the three minutes that `stage_all`
/// is given for 20,000 loose objects (2026-10-30, run 41071561448: 5 s when the Mac is quiet, over 180 s under a load of ten and more). The
/// bound of the program is the same; the test no longer asks the disk of a busy machine for more than it needs.
#[test]
fn many_new_files_in_one_folder_are_looked_at_and_staged_within_their_bounds() {
    let Some(place) = Place::new("unhappy-many") else { return };
    let lab = Lab::new(&place);
    let plain = base(&lab);
    let (_world, repo) = plain_world(&lab, &plain);
    let count = 8_000;
    for number in 0..count {
        fs::write(repo.join(format!("dir/f{number:05}.txt")), format!("file {number}\n")).unwrap();
    }
    let mut matrix = Matrix::new("8,000 files");
    let size = count as u64 * 40;
    matrix.cell("status", size, || {
        let found = status(&repo).map_err(|error| error.to_string())?;
        if found.files.len() != MOST_FILES || found.files.len() + found.more != count {
            return Err(format!("{} files kept and {} more, of {count}", found.files.len(), found.more));
        }
        Ok(())
    });
    matrix.cell("stage_all and commit", size, || {
        stage_all(&repo).map_err(|error| error.to_string())?;
        commit(&repo, "twenty thousand files", false).map_err(|error| error.to_string())?;
        let found = status(&repo).map_err(|error| error.to_string())?;
        if found.files.is_empty() && found.more == 0 { Ok(()) } else { Err(format!("{} files left after the commit", found.files.len() + found.more)) }
    });
    matrix.cell("branch_changes", size, || branch_changes(&repo).map(|_| ()).map_err(|error| error.to_string()));
    matrix.cell("graph", size, || graph(&repo, "main").map(|_| ()).map_err(|error| error.to_string()));
    matrix.cell("probe", size, || probe(&repo, "main").map(|_| ()).map_err(|error| error.to_string()));
    matrix.cell("log", size, || log(&repo, 5).map(|_| ()).map_err(|error| error.to_string()));
    matrix.end();
}

// ---- the bytes of a file ------------------------------------------------------------------------------------------------------------

/// Twelve lines that end as `ends` say (`true` is a carriage return and a line feed): the file as a person on another system leaves it.
fn lines_ending(ends: &[bool], change: &[usize]) -> Vec<u8> {
    let mut out = Vec::new();
    for (index, crlf) in ends.iter().enumerate() {
        let text = if change.contains(&index) { format!("line {} changed", index + 1) } else { format!("line {}", index + 1) };
        out.extend_from_slice(text.as_bytes());
        out.extend_from_slice(if *crlf { b"\r\n" } else { b"\n" });
    }
    out
}

#[test]
fn a_hunk_of_a_file_with_carriage_returns_keeps_every_byte_of_what_is_not_in_it() {
    let Some(place) = Place::new("unhappy-crlf") else { return };
    let lab = Lab::new(&place);
    let mut matrix = Matrix::new("carriage returns");
    let all_crlf = vec![true; 12];
    let mixed: Vec<bool> = (0..12).map(|number| number % 3 == 0).collect();
    for (label, ends) in [("every line", all_crlf), ("some lines", mixed)] {
        let world = lab.folder();
        let repo = lab.init(&world, "repo");
        let (old, new) = (lines_ending(&ends, &[]), lines_ending(&ends, &[1, 10]));
        fs::write(repo.join("c.txt"), &old).unwrap();
        lab.save(&repo, "crlf");
        fs::write(repo.join("c.txt"), &new).unwrap();
        let found = hunks(&repo, "c.txt", Scope::Unstaged).unwrap();
        assert_eq!(found.len(), 2, "{label}: two hunks");
        let (first, second) = (found[0].head.clone(), found[1].head.clone());
        let first_only = lines_ending(&ends, &[1]);
        let second_only = lines_ending(&ends, &[10]);
        matrix.cell(&format!("stage_hunk, {label} end in a carriage return"), 0, || {
            stage_hunk(&repo, "c.txt", &first).map_err(|error| error.to_string())?;
            let staged = staged_bytes(&lab, &repo, "c.txt");
            if staged == first_only { Ok(()) } else { Err(format!("the index has {:?}, not {:?}", String::from_utf8_lossy(&staged), String::from_utf8_lossy(&first_only))) }
        });
        matrix.cell(&format!("revert_hunk, {label} end in a carriage return"), 0, || {
            revert_hunk(&repo, "c.txt", &second).map_err(|error| error.to_string())?;
            let now = fs::read(repo.join("c.txt")).unwrap();
            if now == first_only { Ok(()) } else { Err(format!("the file has {:?}, not {:?}", String::from_utf8_lossy(&now), String::from_utf8_lossy(&first_only))) }
        });
        matrix.cell(&format!("unstage_hunk, {label} end in a carriage return"), 0, || {
            unstage_hunk(&repo, "c.txt", &first).map_err(|error| error.to_string())?;
            let staged = staged_bytes(&lab, &repo, "c.txt");
            if staged == old { Ok(()) } else { Err(format!("the index has {:?}, not {:?}", String::from_utf8_lossy(&staged), String::from_utf8_lossy(&old))) }
        });
        let _ = second_only;
    }
    matrix.end();
}

#[cfg(unix)]
#[test]
fn a_file_whose_only_change_is_its_mode_is_shown_staged_and_taken_back() {
    let Some(place) = Place::new("unhappy-mode") else { return };
    let lab = Lab::new(&place);
    let plain = base(&lab);
    let built = mode_only(&lab, &plain);
    let repo = built.world.join("repo");
    let mut matrix = Matrix::new("mode only");
    matrix.cell("status shows it", 0, || {
        let found = status(&repo).map_err(|error| error.to_string())?;
        match found.files.iter().find(|file| file.path == "run.sh") {
            Some(file) if file.worktree == Some(Kind::Modified) => Ok(()),
            other => Err(format!("run.sh stands as {other:?}")),
        }
    });
    matrix.cell("diff names the mode", 0, || {
        let text = diff_in(&repo, Some("run.sh"), Scope::Unstaged, 3).map_err(|error| error.to_string())?;
        if text.contains("old mode 100644") && text.contains("new mode 100755") { Ok(()) } else { Err(format!("the diff is {text:?}")) }
    });
    matrix.cell("it has no hunk to stage", 0, || {
        let found = hunks(&repo, "run.sh", Scope::Unstaged).map_err(|error| error.to_string())?;
        if found.is_empty() { Ok(()) } else { Err(format!("{} hunks", found.len())) }
    });
    matrix.cell("discard puts the mode back", 0, || {
        discard(&repo, &["run.sh".to_string()], true).map_err(|error| error.to_string())?;
        let mode = std::os::unix::fs::PermissionsExt::mode(&fs::metadata(repo.join("run.sh")).unwrap().permissions()) & 0o777;
        if mode == 0o644 { Ok(()) } else { Err(format!("the mode is {mode:o}")) }
    });
    matrix.end();
}

// ---- what a person has in the git config ---------------------------------------------------------------------------------------

/// What a person may have put in their global git config, and what that does to a program that is not a person at a terminal. Each is run
/// through every call, and what it answers is told against what it answers with the plainest config (`CONFIG_ALIKE`: the calls whose answer is
/// the same are all of them, but where the config is the person's own mark of what they want: an identity that is not there, a signing that
/// cannot be done).
const CONFIGS: &[(&str, &str)] = &[
    ("gpgsign_with_no_program", "[commit]\n\tgpgsign = true\n[gpg]\n\tprogram = /nonexistent/gpg\n"),
    ("gpgsign_ssh_with_no_key", "[commit]\n\tgpgsign = true\n[gpg]\n\tformat = ssh\n"),
    ("use_config_only_and_no_name", "[user]\n\tuseConfigOnly = true\n"),
    ("pager_that_fails", "[core]\n\tpager = sh -c 'exit 3'\n[pager]\n\tdiff = sh -c 'exit 3'\n\tlog = sh -c 'exit 3'\n\tbranch = sh -c 'exit 3'\n\tshow = sh -c 'exit 3'\n"),
    ("external_diff_that_is_not_there", "[diff]\n\texternal = /nonexistent/difftool\n\ttool = nothing\n"),
    ("colour_always", "[color]\n\tui = always\n\tdiff = always\n\tstatus = always\n\tbranch = always\n"),
    ("untracked_files_hidden", "[status]\n\tshowUntrackedFiles = no\n"),
    ("autocrlf_true_and_safecrlf_warn", "[core]\n\tautocrlf = true\n\tsafecrlf = warn\n"),
    ("autocrlf_input_and_safecrlf_true", "[core]\n\tautocrlf = input\n\tsafecrlf = true\n"),
    ("push_default_nothing", "[push]\n\tdefault = nothing\n"),
    ("push_default_current", "[push]\n\tdefault = current\n"),
    ("push_auto_setup_remote", "[push]\n\tautoSetupRemote = true\n\tfollowTags = true\n"),
    ("pull_rebase_true", "[pull]\n\trebase = true\n"),
    ("pull_ff_only_set", "[pull]\n\tff = only\n"),
    ("init_default_branch_trunk", "[init]\n\tdefaultBranch = trunk\n"),
    ("diff_noprefix", "[diff]\n\tnoprefix = true\n"),
    ("diff_mnemonic_prefix", "[diff]\n\tmnemonicPrefix = true\n"),
    ("status_branch_short_no_ahead_behind", "[status]\n\tbranch = true\n\tshort = true\n\taheadBehind = false\n"),
    ("hints_off_and_log_options", "[advice]\n\tdetachedHead = false\n\tstatusHints = false\n[log]\n\tdecorate = full\n\tabbrevCommit = false\n\tdate = relative\n[format]\n\tpretty = oneline\n"),
    ("quotepath_on_and_precompose_off", "[core]\n\tquotepath = true\n\tprecomposeunicode = false\n\tignorecase = true\n"),
    ("editor_that_is_not_there", "[core]\n\teditor = /nonexistent/editor\n\tsequenceEditor = /nonexistent/editor\n"),
    ("commit_template_that_is_not_there", "[commit]\n\ttemplate = /nonexistent/template\n"),
    ("merge_no_ff_and_conflict_style", "[merge]\n\tff = false\n\tconflictStyle = diff3\n\ttool = nothing\n"),
    ("fsmonitor_that_is_not_there", "[core]\n\tfsmonitor = /nonexistent/hook\n\tuntrackedCache = true\n"),
    ("hooks_folder_that_is_not_there", "[core]\n\thooksPath = /nonexistent/hooks\n"),
    ("branch_sort_and_columns", "[column]\n\tui = always\n[branch]\n\tsort = -committerdate\n\tautoSetupMerge = always\n\tautoSetupRebase = always\n"),
    ("abbrev_twelve", "[core]\n\tabbrev = 12\n"),
    ("submodule_recurse", "[submodule]\n\trecurse = true\n[fetch]\n\tprune = true\n\tpruneTags = true\n\trecurseSubmodules = true\n"),
    ("rename_and_copy_detection_on", "[diff]\n\trenames = copies\n\tcolorMoved = zebra\n\talgorithm = patience\n\tcontext = 0\n\tinterHunkContext = 5\n\twordRegex = x\n"),
    ("credential_helper_that_fails", "[credential]\n\thelper = !exit 1\n[core]\n\taskPass = /nonexistent/askpass\n"),
    ("transfer_checks_objects", "[transfer]\n\tfsckObjects = true\n[receive]\n\tfsckObjects = true\n"),
];

/// The configs whose mark is that some call ends in a way that the plainest config does not (the call that is named, and why).
const CONFIG_DIFFERS: &[(&str, &[&str])] = &[
    // No name, and a config that will not guess one: nothing can be committed, and nobody is the author.
    ("use_config_only_and_no_name", &["author", "commit", "commit_amend", "commit_paths"]),
    // A longer `index` line in a diff, and two hunks that the person's own `interHunkContext` joins: the text is another and says the same.
    ("abbrev_twelve", &["diff_unstaged", "diff_staged", "diff_head", "diff_branch_base"]),
    ("rename_and_copy_detection_on", &["diff_unstaged", "diff_head", "diff_branch_base", "hunks"]),
    // A signing that cannot be done: a commit is refused, and says so.
    ("gpgsign_with_no_program", &["commit", "commit_amend", "commit_paths"]),
    ("gpgsign_ssh_with_no_key", &["commit", "commit_amend", "commit_paths"]),
    // A template that is not there is a commit that cannot be made.
    ("commit_template_that_is_not_there", &["commit", "commit_amend", "commit_paths"]),
];

/// The global git config of the test: the person's, with something more in it.
fn use_config(lab: &Lab, who: bool, more: &str) {
    lab.place.identify(who);
    let path = lab.place.dir.join("home/gitconfig");
    let was = fs::read_to_string(&path).unwrap();
    fs::write(&path, format!("{was}{more}")).unwrap();
}

/// Compares what each call said with what it said with the plainest config: where they differ, and the config does not say it should, the cell failed.
fn compare_with_plain(lab: &Lab, config: &str, found: &BTreeMap<&'static str, Said>, plain: &BTreeMap<&'static str, Said>) {
    let allowed = CONFIG_DIFFERS.iter().find(|(name, _)| *name == config).map(|(_, calls)| *calls).unwrap_or(&[]);
    for (call, said) in found {
        if said != &plain[call] && !allowed.contains(call) {
            let failure = format!("{config} x {call}: {} where the plainest config says {}", said.line(), plain[call].line());
            eprintln!("CONFIG DIFFERS {failure}");
            lab.failed.borrow_mut().push(failure);
        }
    }
}

/// Each of the configs that this piece takes, set in turn, against none: every call answers as it does with none, but where the config is meant to change it.
/// Every piece asks the plainest config too, which is what the others are told against.
fn configs_do_not_change_what_each_call_does(part: usize, parts: usize) {
    let Some(place) = Place::new(&format!("unhappy-config-{part}")) else { return };
    let lab = Lab::new(&place);
    let plain = base(&lab);
    let built = plain_dirty(&lab, &plain);
    let control = through(&lab, "config_plainest", &built);
    let pieces = Pieces::new(part, parts);
    for (name, more) in CONFIGS {
        if !pieces.mine() {
            continue;
        }
        use_config(&lab, *name != "use_config_only_and_no_name", more);
        let found = through(&lab, &format!("config_{name}"), &built);
        compare_with_plain(&lab, name, &found, &control);
    }
    lab.finish();
}

// Ten tests, each of every tenth config: all of them in one took two minutes with a compile running beside it, and a test that takes two is a failure at the gate
// (it was two tests of every other config, and each of those was the longest test of the gate).
pieces!(
    configs_do_not_change_what_each_call_does,
    10,
    what_a_person_has_in_their_git_config_does_not_change_what_each_call_does_part_1_of_10: 0,
    what_a_person_has_in_their_git_config_does_not_change_what_each_call_does_part_2_of_10: 1,
    what_a_person_has_in_their_git_config_does_not_change_what_each_call_does_part_3_of_10: 2,
    what_a_person_has_in_their_git_config_does_not_change_what_each_call_does_part_4_of_10: 3,
    what_a_person_has_in_their_git_config_does_not_change_what_each_call_does_part_5_of_10: 4,
    what_a_person_has_in_their_git_config_does_not_change_what_each_call_does_part_6_of_10: 5,
    what_a_person_has_in_their_git_config_does_not_change_what_each_call_does_part_7_of_10: 6,
    what_a_person_has_in_their_git_config_does_not_change_what_each_call_does_part_8_of_10: 7,
    what_a_person_has_in_their_git_config_does_not_change_what_each_call_does_part_9_of_10: 8,
    what_a_person_has_in_their_git_config_does_not_change_what_each_call_does_part_10_of_10: 9,
);

// ---- the hooks of a person's ----------------------------------------------------------------------------------------------------

/// The hooks that a person may have for every project, by what each does to the call that runs it.
const HOOKS: &[(&str, &str, &str)] = &[
    ("pre_commit_fails", "pre-commit", "echo 'lint: 3 problems' >&2\nexit 1"),
    ("pre_commit_says_5_mb_and_fails", "pre-commit", "head -c 5242880 /dev/zero | tr '\\0' 'x' >&2\nexit 1"),
    ("pre_commit_reads_its_input", "pre-commit", "cat > /dev/null\nexit 0"),
    ("commit_msg_fails", "commit-msg", "echo 'subject is too long' >&2\nexit 1"),
    ("prepare_commit_msg_fails", "prepare-commit-msg", "exit 1"),
    ("pre_push_fails", "pre-push", "echo 'tests failed' >&2\nexit 1"),
    ("post_checkout_fails", "post-checkout", "echo 'npm install failed' >&2\nexit 1"),
    ("post_commit_fails", "post-commit", "exit 1"),
    ("post_merge_fails", "post-merge", "exit 1"),
    ("reference_transaction_fails", "reference-transaction", "exit 1"),
    ("pre_auto_gc_fails", "pre-auto-gc", "exit 1"),
];

fn the_hooks(part: usize, parts: usize) {
    let Some(place) = Place::new(&format!("unhappy-hooks-{part}")) else { return };
    let lab = Lab::new(&place);
    let plain = base(&lab);
    let built = plain_dirty(&lab, &plain);
    let pieces = Pieces::new(part, parts);
    for (name, hook, script) in HOOKS {
        if !pieces.mine() {
            continue;
        }
        place.hook(hook, script);
        through(&lab, &format!("hook_{name}"), &built);
        let _ = fs::remove_file(place.dir.join("hooks").join(hook));
    }
    lab.finish();
}

pieces!(
    the_hooks,
    4,
    the_hooks_of_a_person_are_each_asked_everything_part_1_of_4: 0,
    the_hooks_of_a_person_are_each_asked_everything_part_2_of_4: 1,
    the_hooks_of_a_person_are_each_asked_everything_part_3_of_4: 2,
    the_hooks_of_a_person_are_each_asked_everything_part_4_of_4: 3,
);

// ---- remotes that are not what they were -----------------------------------------------------------------------------------------

/// The world of a project, with its remote changed by `change`, given the world's folder.
fn remote_is(lab: &Lab, base: &Path, change: &dyn Fn(&Lab, &Path, &Path)) -> Built {
    let (world, repo) = plain_world(lab, base);
    dirty(lab, &repo);
    change(lab, &world, &repo);
    Built::plain(world)
}

fn the_remotes(part: usize, parts: usize) {
    let Some(place) = Place::new(&format!("unhappy-remotes-{part}")) else { return };
    let lab = Lab::new(&place);
    let plain = base(&lab);
    let states: Vec<(&str, Make)> = vec![
        state("remote_path_is_gone", || remote_is(&lab, &plain, &|lab, _, repo| drop(lab.git(repo, &["remote", "set-url", "origin", "/nonexistent/path/to/origin"])))),
        // The remote is as it was; its hook that declines is put in while this state is asked (below), for the hooks folder of the place is every repository's.
        state("remote_rejects_every_push", || remote_is(&lab, &plain, &|_, _, _| {})),
        state("remote_has_moved_on", || {
            remote_is(&lab, &plain, &|lab, world, _| {
                let origin = world.join("origin");
                lab.git(world, &["clone", "-q", &origin.display().to_string(), "second"]);
                let second = world.join("second");
                lab.write(&second, "from-second.txt", "another person\n");
                lab.save(&second, "another person's commit");
                lab.git(&second, &["push", "-q", "origin", "HEAD:main"]);
            })
        }),
        state("remote_has_no_branches", || {
            remote_is(&lab, &plain, &|lab, world, repo| {
                let empty = lab.bare(world, "empty");
                lab.git(repo, &["remote", "set-url", "origin", &empty.display().to_string()]);
            })
        }),
        // (A remote that is a port that refuses is not asked here: the git of an automated job is allowed the `file` transport only, and says `transport 'http' not allowed`.)
        state("remote_is_a_file_that_is_not_a_repository", || {
            remote_is(&lab, &plain, &|lab, world, repo| {
                fs::write(world.join("not-a-repository"), "plain text\n").unwrap();
                lab.git(repo, &["remote", "set-url", "origin", &world.join("not-a-repository").display().to_string()]);
            })
        }),
        state("remote_is_not_set_in_the_config", || remote_is(&lab, &plain, &|lab, _, repo| drop(lab.git(repo, &["remote", "remove", "origin"])))),
    ];
    let pieces = Pieces::new(part, parts);
    for (name, make) in &states {
        if !pieces.mine() {
            continue;
        }
        let built = make();
        if *name == "remote_rejects_every_push" {
            place.hook("pre-receive", "echo 'this repository is frozen'\nexit 1");
        }
        through(&lab, name, &built);
        let _ = fs::remove_file(place.dir.join("hooks/pre-receive"));
    }
    lab.finish();
}

pieces!(
    the_remotes,
    2,
    the_remotes_that_are_not_what_they_were_are_each_asked_everything_part_1_of_2: 0,
    the_remotes_that_are_not_what_they_were_are_each_asked_everything_part_2_of_2: 1,
);

// ---- the defects that the census found ---------------------------------------------------------------------------------------------
//
// Each test below is the one cell of the census, made small, that a mend of `gitops.rs` turns from red to green. They fail on the code as it was.

/// The first line of each file's part of a diff, which is where a window or an agent reads the name of the file from.
fn headers_of(text: &str) -> Vec<String> {
    text.lines().filter(|line| line.starts_with("diff --git ")).map(str::to_string).collect()
}

#[test]
fn a_diff_names_each_file_as_a_and_b_whatever_the_person_has_set_for_the_prefixes() {
    let Some(place) = Place::new("unhappy-prefix") else { return };
    let lab = Lab::new(&place);
    let plain = base(&lab);
    let built = plain_dirty(&lab, &plain);
    let repo = built.world.join("repo");
    let mut matrix = Matrix::new("diff prefixes");
    for (label, more) in [
        ("diff.noprefix", "[diff]\n\tnoprefix = true\n"),
        ("diff.mnemonicPrefix", "[diff]\n\tmnemonicPrefix = true\n"),
        ("noprefix with a pair of the person's own", "[diff]\n\tnoprefix = true\n\tsrcPrefix = x/\n\tdstPrefix = y/\n"),
    ] {
        use_config(&lab, true, more);
        for (what, file, scope) in [("not staged", "a.txt", Scope::Unstaged), ("staged", "b.txt", Scope::Staged), ("against HEAD", "a.txt", Scope::Head), ("against the base", "a.txt", Scope::BranchBase)] {
            matrix.cell(&format!("{label}: {what}"), 0, || {
                let text = diff_in(&repo, Some(file), scope, 3).map_err(|error| error.to_string())?;
                let want = format!("diff --git a/{file} b/{file}");
                match headers_of(&text).as_slice() {
                    [only] if *only == want => Ok(()),
                    found => Err(format!("the header is {found:?}, not {want:?}")),
                }
            });
        }
        matrix.cell(&format!("{label}: the whole project"), 0, || {
            let text = diff_in(&repo, None, Scope::Unstaged, 3).map_err(|error| error.to_string())?;
            let found = headers_of(&text);
            if !found.is_empty() && found.iter().all(|line| line.starts_with("diff --git a/") && line.contains(" b/")) { Ok(()) } else { Err(format!("the headers are {found:?}")) }
        });
        #[cfg(feature = "gui")]
        matrix.cell(&format!("{label}: what a pull request would show"), 0, || {
            let text = branch_diff(&repo, "main").map_err(|error| error.to_string())?;
            match headers_of(&text).as_slice() {
                [only] if only == "diff --git a/dir/c.txt b/dir/c.txt" => Ok(()),
                found => Err(format!("the headers are {found:?}")),
            }
        });
    }
    matrix.end();
}

#[test]
fn unstage_all_leaves_a_merge_that_waits_standing_and_does_not_stop_half_way() {
    let Some(place) = Place::new("unhappy-unstage-all") else { return };
    let lab = Lab::new(&place);
    let plain = base(&lab);
    let mut matrix = Matrix::new("unstage_all");
    let nothing_staged = |root: &Path| match status(root) {
        Ok(found) if found.staged().next().is_none() => Ok(()),
        Ok(found) => Err(format!("{} files are still staged", found.staged().count())),
        Err(error) => Err(error.to_string()),
    };

    let waiting = merge_waiting(&lab, &plain);
    let repo = waiting.world.join("repo");
    matrix.cell("a merge that waits for its message is still one", 0, || {
        unstage_all(&repo).map_err(|error| error.to_string())?;
        if !repo.join(".git/MERGE_HEAD").exists() {
            return Err("MERGE_HEAD is gone: the merge that waited for its message was ended".to_string());
        }
        nothing_staged(&repo)
    });

    // A merge that is stopped on a conflict is HIS (`HIS`): the one reading of the call there is not clear (refuse, or leave the conflicts and unstage the rest).
    let first = unborn(&lab);
    let repo = first.world.join("repo");
    matrix.cell("before the first commit, all that is staged is taken out", 0, || {
        unstage_all(&repo).map_err(|error| error.to_string())?;
        nothing_staged(&repo)
    });

    for name in ["HEAD.lock", "refs/heads/main.lock"] {
        let locked = lock(&lab, &plain, name, Duration::from_secs(3600));
        let repo = locked.world.join("repo");
        matrix.cell(&format!("with a stale {name}, which the unstaging does not need"), 0, || {
            unstage_all(&repo).map_err(|error| error.to_string())?;
            nothing_staged(&repo)
        });
    }

    let hooked = plain_dirty(&lab, &plain);
    let repo = hooked.world.join("repo");
    place.hook("reference-transaction", "exit 1");
    matrix.cell("with a hook that refuses every change of a ref, which the unstaging makes none of", 0, || {
        unstage_all(&repo).map_err(|error| error.to_string())?;
        nothing_staged(&repo)
    });
    let _ = fs::remove_file(place.dir.join("hooks/reference-transaction"));
    matrix.end();
}

#[test]
fn a_file_whose_name_begins_with_a_dash_can_be_discarded_and_have_its_hunks_moved() {
    let Some(place) = Place::new("unhappy-dash") else { return };
    let lab = Lab::new(&place);
    let world = lab.folder();
    let repo = lab.init(&world, "repo");
    let lines = |changed: bool| -> String { (1..=12).map(|number| if changed && (number == 2 || number == 11) { format!("line {number} changed\n") } else { format!("line {number}\n") }).collect() };
    lab.write(&repo, "-dash.txt", &lines(false));
    lab.save(&repo, "a file with a dash");
    lab.write(&repo, "-dash.txt", &lines(true));
    // As the window names it: `./` in front is the one way that git does not take it for an option.
    let name = "./-dash.txt";
    let head = hunks(&repo, name, Scope::Unstaged).unwrap().first().map(|hunk| hunk.head.clone()).expect("two hunks are read");
    let entry = |root: &Path| shown(root).map(|all| all.get("-dash.txt").copied());
    let mut matrix = Matrix::new("a dash in front of a name");

    let copy = lab.copy_world(&world).join("repo");
    matrix.cell("discard", 0, || {
        discard(&copy, &[name.to_string()], true).map_err(|error| error.to_string())?;
        if entry(&copy)?.is_none() && fs::read(copy.join("-dash.txt")).unwrap() == lines(false).into_bytes() { Ok(()) } else { Err(format!("it stands as {:?}", entry(&copy))) }
    });
    let copy = lab.copy_world(&world).join("repo");
    matrix.cell("stage_hunk", 0, || {
        stage_hunk(&copy, name, &head).map_err(|error| error.to_string())?;
        match entry(&copy)? {
            Some((Some(Kind::Modified), Some(Kind::Modified), false)) => Ok(()),
            other => Err(format!("it stands as {other:?}")),
        }
    });
    let copy = lab.copy_world(&world).join("repo");
    lab.git(&copy, &["add", "-A"]);
    matrix.cell("unstage_hunk", 0, || {
        let staged = hunks(&copy, name, Scope::Staged).map_err(|error| error.to_string())?;
        unstage_hunk(&copy, name, &staged[0].head).map_err(|error| error.to_string())?;
        match entry(&copy)? {
            Some((Some(Kind::Modified), Some(Kind::Modified), false)) => Ok(()),
            other => Err(format!("it stands as {other:?}")),
        }
    });
    let copy = lab.copy_world(&world).join("repo");
    matrix.cell("revert_hunk", 0, || {
        revert_hunk(&copy, name, &head).map_err(|error| error.to_string())?;
        let now = fs::read_to_string(copy.join("-dash.txt")).unwrap();
        if now.contains("line 2\n") && now.contains("line 11 changed\n") { Ok(()) } else { Err(format!("the file holds {now:?}")) }
    });
    matrix.end();
}

/// A world where `repo` is one commit BEHIND `origin/main`, which is a pull that only moves forward.
fn behind(lab: &Lab, base: &Path) -> Built {
    let (world, repo) = plain_world(lab, base);
    lab.git(&repo, &["reset", "-q", "--hard", "origin/main"]);
    let second = lab.place.clone_of(&world.join("origin"), &format!("{}/second", world.file_name().and_then(|name| name.to_str()).unwrap()));
    lab.write(&second, "from-second.txt", "another person\n");
    lab.save(&second, "another person's commit");
    lab.git(&second, &["push", "-q", "origin", "HEAD:main"]);
    Built::plain(world)
}

#[test]
fn a_switch_or_a_pull_that_cannot_write_its_ref_is_refused_before_it_changes_anything() {
    let Some(place) = Place::new("unhappy-ref-locks") else { return };
    let lab = Lab::new(&place);
    let plain = base(&lab);
    let hour = Duration::from_secs(3600);
    let mut matrix = Matrix::new("ref locks");
    // `git checkout` and `git pull --ff-only` write the index and the files first and the ref last: a lock left on the ref stops them at the end.
    let refused = |lab: &Lab, built: &Built, ask: &dyn Fn(&Path) -> Result<(), Error>| -> Result<(), String> {
        let before = snap(lab, &built.world, built);
        let answer = ask(&built.world.join("repo"));
        let after = snap(lab, &built.world, built);
        match answer {
            Err(Error::Busy) if before == after => Ok(()),
            Err(Error::Busy) => Err(format!("it said that git is busy and the project is not as it was: {}", what_differs(&before, &after))),
            other => Err(format!("answered {other:?}")),
        }
    };
    for (name, age) in [("HEAD.lock", hour), ("HEAD.lock", Duration::ZERO)] {
        let built = lock(&lab, &plain, name, age);
        matrix.cell(&format!("switch, with a {name} that is {}", if age.is_zero() { "fresh" } else { "an hour old" }), 0, || refused(&lab, &built, &|root| switch(root, "other")));
    }
    for name in ["HEAD.lock", "refs/heads/main.lock"] {
        let built = behind(&lab, &plain);
        let file = built.world.join("repo/.git").join(name);
        fs::write(&file, "").unwrap();
        matrix.cell(&format!("pull_ff_only, with a {name}"), 0, || refused(&lab, &built, &|root| pull_ff_only(root).map(|_| ())));
    }
    // And with no lock both do what they are asked: a refusal that is made before the call must not be made always.
    let free = behind(&lab, &plain);
    matrix.cell("pull_ff_only, with no lock, moves forward", 0, || {
        let root = free.world.join("repo");
        pull_ff_only(&root).map_err(|error| error.to_string())?;
        if root.join("from-second.txt").exists() { Ok(()) } else { Err("the other person's file did not come".to_string()) }
    });
    let free = plain_dirty(&lab, &plain);
    matrix.cell("switch, with no lock, leaves", 0, || {
        let root = free.world.join("repo");
        switch(&root, "other").map_err(|error| error.to_string())?;
        match status(&root) {
            Ok(found) if found.branch.name.as_deref() == Some("other") => Ok(()),
            other => Err(format!("it stands as {:?}", other.map(|found| found.branch.name))),
        }
    });
    matrix.end();
}

#[test]
fn a_commit_is_not_taken_back_where_there_is_no_work_tree() {
    let Some(place) = Place::new("unhappy-undo-bare") else { return };
    let lab = Lab::new(&place);
    let plain = base(&lab);
    let mut matrix = Matrix::new("undo_last_commit");
    for (label, built) in [("a bare repository", bare(&lab, &plain)), ("the git folder of a project", inside_git(&lab, &plain))] {
        matrix.cell(label, 0, || {
            let before = snap(&lab, &built.world, &built);
            let answer = undo_last_commit(&built.world.join(&built.root));
            let after = snap(&lab, &built.world, &built);
            match answer {
                Err(_) if before == after => Ok(()),
                Err(error) => Err(format!("it said no ({error}) and the project is not as it was: {}", what_differs(&before, &after))),
                Ok(undone) => Err(format!("it took the commit {} back, in a folder that has nothing to take it back into: {}", undone.short, what_differs(&before, &after))),
            }
        });
    }
    matrix.end();
}

#[test]
fn a_repository_that_git_cannot_enter_is_not_blamed_on_who_the_person_is() {
    let Some(place) = Place::new("unhappy-who") else { return };
    let lab = Lab::new(&place);
    let plain = base(&lab);
    let broken = core_worktree_missing(&lab, &plain);
    let root = broken.world.join("repo");
    let mut matrix = Matrix::new("who is committing");
    type Call<'a> = Box<dyn Fn() -> Result<(), Error> + 'a>;
    let calls: [(&str, Call<'_>); 3] = [
        ("commit", Box::new(|| commit(&root, "a change", false).map(|_| ()))),
        ("commit_paths", Box::new(|| commit_paths(&root, "a change", &paths(&["a.txt"])).map(|_| ()))),
        ("author", Box::new(|| author(&root).map(|_| ()))),
    ];
    for (name, call) in &calls {
        matrix.cell(&format!("{name}: a core.worktree that is not there"), 0, || match call() {
            Err(Error::NoIdentity) => Err("it says that git does not know who the person is, and the person is set; git cannot enter the folder".to_string()),
            Err(_) => Ok(()),
            Ok(()) => Err("it did what it was asked in a folder that git cannot enter".to_string()),
        });
    }
    // The same words are still said where they are true.
    use_config(&lab, false, "");
    let sound = plain_dirty(&lab, &plain);
    let root = sound.world.join("repo");
    matrix.cell("a person who has no name set is told so", 0, || match commit(&root, "a change", false) {
        Err(Error::NoIdentity) => Ok(()),
        other => Err(format!("answered {other:?}")),
    });
    matrix.end();
}

#[test]
fn the_words_for_a_name_with_a_line_break_in_it_are_one_line() {
    for name in ["new\nline.txt", "tab\there.txt", "bell\u{7}.txt", "escape\u{1b}[31m.txt", "carriage\rreturn.txt", "turned\u{202e}round.txt"] {
        // A name is said in the words of three refusals: a path that is none of the project's, a path that has not changed, a branch that git would not take.
        for words in [
            Error::BadPath { path: name.to_string() }.to_string(),
            Error::NoChange { path: name.to_string() }.to_string(),
            Error::BadName { name: name.to_string() }.to_string(),
        ] {
            assert_eq!(words_trouble(&words), None, "{name:?} says {words:?}");
            assert!(!words.chars().any(|ch| ch.is_control() || crate::graphemes::is_unseen(ch)), "{name:?} says {words:?}");
            assert!(words.contains(".txt"), "what is left of the name is still said: {words:?}");
        }
    }
}

#[test]
fn a_push_that_is_stopped_says_what_stopped_it_and_not_only_that_it_was_stopped() {
    let Some(place) = Place::new("unhappy-push-words") else { return };
    let lab = Lab::new(&place);
    let plain = base(&lab);
    let mut matrix = Matrix::new("push words");
    // Git ends a push that failed with a line that says no more than that (`error: failed to push some refs to '...'`): what the hook said is the line before it.
    let own_hook = plain_dirty(&lab, &plain);
    place.hook("pre-push", "echo 'tests failed' >&2\nexit 1");
    matrix.cell("a pre-push hook of the person's", 0, || match push(&own_hook.world.join("repo"), false) {
        Err(error) if error.to_string().contains("tests failed") && words_trouble(&error.to_string()).is_none() => Ok(()),
        other => Err(format!("answered {other:?}")),
    });
    let _ = fs::remove_file(place.dir.join("hooks/pre-push"));
    let declined = plain_dirty(&lab, &plain);
    place.hook("pre-receive", "echo 'this repository is frozen'\nexit 1");
    matrix.cell("a remote whose hook declines the push", 0, || match push(&declined.world.join("repo"), false) {
        Err(error) if error.to_string().contains("this repository is frozen") && words_trouble(&error.to_string()).is_none() => Ok(()),
        other => Err(format!("answered {other:?}")),
    });
    let _ = fs::remove_file(place.dir.join("hooks/pre-receive"));
    matrix.end();
}

// ---- the same states, asked for a task's Worktree and for a checkpoint ----------------------------------------------------------------
//
// `worktree.rs` and `checkpoint.rs` run a git of their own: it does not take the variables that `Place` gives the calls above, so what a state is made of
// here is made with `Place`, and what these two are asked is asked of the folders it made. Each state is asked in a COPY of its world.

/// Every state of the census that is a project to look at, by the name that the report gives it.
fn every_state<'a>(lab: &'a Lab<'a>, plain: &'a Path) -> Vec<(&'static str, Make<'a>)> {
    let hour = Duration::from_secs(3600);
    vec![
        state("plain", move || plain_dirty(lab, plain)),
        state("unborn", move || unborn(lab)),
        state("detached", move || detached(lab, plain)),
        state("branch_slash", move || named_branch(lab, plain, "feature/deep/er")),
        state("branch_unicode", move || named_branch(lab, plain, "ветка-é-日本")),
        state("merge_conflict", move || merge_conflict(lab, plain)),
        state("merge_waiting", move || merge_waiting(lab, plain)),
        state("rebase_conflict", move || rebase_conflict(lab, plain)),
        state("cherry_pick_conflict", move || cherry_pick_conflict(lab, plain)),
        state("revert_conflict", move || revert_conflict(lab, plain)),
        state("bisecting", move || bisecting(lab, plain)),
        state("index_lock_stale", move || lock(lab, plain, "index.lock", hour)),
        state("head_lock_stale", move || lock(lab, plain, "HEAD.lock", hour)),
        state("branch_ref_lock_stale", move || lock(lab, plain, "refs/heads/main.lock", hour)),
        state("shallow", move || shallow(lab, plain)),
        state("linked_worktree", move || linked_worktree(lab, plain)),
        state("orphan_moved", move || orphan_moved(lab, plain)),
        state("orphan_deleted", move || orphan_deleted(lab, plain)),
        state("bare", move || bare(lab, plain)),
        state("inside_git", move || inside_git(lab, plain)),
        state("submodule_dirty", move || submodule_dirty(lab, plain)),
        state("submodule_uninitialised", move || submodule_uninitialised(lab, plain)),
        state("sparse", move || sparse(lab, plain)),
        state("separate_git_dir", move || separate_git_dir(lab, plain)),
        state("core_worktree_same", move || core_worktree_same(lab, plain)),
        state("core_worktree_missing", move || core_worktree_missing(lab, plain)),
        state("file_became_folder", move || file_became_folder(lab, plain)),
        state("folder_became_file", move || folder_became_file(lab, plain)),
        state("links", move || links(lab, plain)),
        state("ignored", move || ignored(lab, plain)),
        state("case_pair", move || case_pair(lab, plain)),
        #[cfg(unix)]
        state("mode_only", move || mode_only(lab, plain)),
        state("odd_names", move || named_files(lab, plain)),
    ]
}

impl<'l> Snap<'l> {
    /// The same, with the refs that these name left out: the branch that a task has, or the ref of a checkpoint, which the call is meant to add.
    fn leaving_out(&self, refs: &[&str]) -> Snap<'l> {
        let told = self.told();
        Snap {
            lab: self.lab,
            top: self.top.clone(),
            here: self.here.clone(),
            told: OnceCell::from(Told {
                status: told.status.clone(),
                index: told.index.clone(),
                head: told.head.clone(),
                // The line that says how `for-each-ref` ended is the first of the text: a ref that is left out must not take it away.
                refs: without(told.refs.strip_prefix("Some(0) ").unwrap_or(&told.refs), refs),
            }),
            still: self.still,
            marks: self.marks.clone(),
            locks: self.locks.clone(),
            files: self.files.clone(),
            kept: self.kept.clone(),
        }
    }
}

/// Whether the project is as it was but for the refs that are named, and in a line what is not.
fn unchanged_but(before: &Snap<'_>, after: &Snap<'_>, refs: &[&str]) -> Result<(), String> {
    // Where the bytes of the world are the same, nothing was added, and the refs that are left out are the same in both.
    if before.still == after.still && before == after {
        return Ok(());
    }
    let (before, after) = (before.leaving_out(refs), after.leaving_out(refs));
    if before == after { Ok(()) } else { Err(what_differs(&before, &after)) }
}

/// Ends a row of a matrix without stopping the test: the failure is the lab's, which says it after every state was asked.
fn end_row(lab: &Lab, matrix: Matrix) {
    if let Err(panic) = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| matrix.end())) {
        let words = panic.downcast_ref::<String>().cloned().or_else(|| panic.downcast_ref::<&str>().map(|words| words.to_string())).unwrap_or_default();
        lab.failed.borrow_mut().push(words);
    }
}

/// What a task's Worktree is asked in one state, in a copy of it: looked at, planned, made, archived. None of them may panic or take long; a refusal is
/// a line of words and leaves the project as it was and no folder behind; a task that is made is listed as one, changes nothing of the project but the
/// branch it is on, and is taken away again whole.
fn worktree_in(lab: &Lab, state: &str, built: &Built) {
    let world = lab.copy_world(&built.world);
    let root = world.join(&built.root);
    let before = snap(lab, &world, built);
    let tasks = lab.folder();
    let options = worktree::Options { dir: Some(tasks.clone()), cow: Some(false), ..Default::default() };
    let mut matrix = Matrix::new(&format!("{state} | worktree"));
    let project: RefCell<Option<worktree::Project>> = RefCell::new(None);
    let plan: RefCell<Option<worktree::Plan>> = RefCell::new(None);
    let made: RefCell<Option<(PathBuf, String)>> = RefCell::new(None);
    let as_it_was = |what: &str| -> Result<(), String> {
        let after = snap_later(lab, &world, built);
        if after == before { Ok(()) } else { Err(format!("{what} and the project is not as it was: {}", what_differs(&before, &after))) }
    };
    matrix.cell("look", 0, || {
        let began = Instant::now();
        let found = worktree::look(&root);
        let line = match &found {
            Ok(one) => format!("ok: on {:?}, {} branches, unborn {}", one.branch, one.branches.len(), one.unborn),
            Err(words) => format!("refused: {words}"),
        };
        eprintln!("CELL {state} | worktree look | {line}");
        if began.elapsed() > HANG {
            return Err(format!("it took {:?}", began.elapsed()));
        }
        if let Err(words) = &found
            && let Some(trouble) = words_trouble(words)
        {
            return Err(format!("the words of the refusal are {trouble}: {words:?}"));
        }
        *project.borrow_mut() = found.ok();
        as_it_was("it only looks")
    });
    matrix.cell("plan", 0, || {
        let Some(project) = project.borrow().clone() else { return Ok(()) };
        let found = worktree::plan(&project, "audit-task", None, &options);
        let line = match &found {
            Ok(one) => format!("ok: {} from {} at {}", one.branch, one.base, crate::graphemes::head(&one.base_commit, 8)),
            Err(words) => format!("refused: {words}"),
        };
        eprintln!("CELL {state} | worktree plan | {line}");
        match &found {
            Err(words) => {
                if let Some(trouble) = words_trouble(words) {
                    return Err(format!("the words of the refusal are {trouble}: {words:?}"));
                }
                // A project with no commit is told so, whatever it is asked: a person is not told of a branch that is not there.
                if project.without_commits() && words != worktree::NO_COMMITS {
                    return Err(format!("a project with no commit said {words:?}, and not that it has none"));
                }
            }
            Ok(_) if project.without_commits() => return Err("a project with no commit was given a plan".to_string()),
            Ok(_) => {}
        }
        if tasks.exists() {
            return Err("a plan made the folder of the tasks".to_string());
        }
        *plan.borrow_mut() = found.ok();
        as_it_was("it only plans")
    });
    matrix.cell("make", 0, || {
        let verdict = (|| -> Result<(), String> {
            let Some(plan) = plan.borrow().clone() else { return Ok(()) };
            let found = worktree::make_files(&plan);
            let line = match &found {
                Ok(done) => format!("ok: {} notes {:?}", crate::graphemes::head(&done.branch, 40), done.notes),
                Err(words) => format!("refused: {words}"),
            };
            eprintln!("CELL {state} | worktree make | {line}");
            match &found {
                Err(words) => {
                    if let Some(trouble) = words_trouble(words) {
                        return Err(format!("the words of the refusal are {trouble}: {words:?}"));
                    }
                    if plan.path.exists() {
                        return Err(format!("it refused ({words}) and left the folder {} behind", plan.path.display()));
                    }
                    as_it_was(&format!("it refused ({words})"))
                }
                Ok(done) => {
                    *made.borrow_mut() = Some((done.path.clone(), done.branch.clone()));
                    if !done.path.is_dir() {
                        return Err("it said that the Worktree is made and the folder is not there".to_string());
                    }
                    if let Some(trouble) = done.notes.iter().find_map(|note| words_trouble(note).map(|trouble| format!("a note is {trouble}: {note:?}"))) {
                        return Err(trouble);
                    }
                    let listed = worktree::list(&root).map_err(|words| format!("the Worktree is made and the list of them says {words:?}"))?;
                    let listed_as_a_task = listed.iter().any(|entry| entry.origin == worktree::Origin::Task && crate::os_fs::canonical(&entry.path).ok() == crate::os_fs::canonical(&done.path).ok());
                    if !listed_as_a_task {
                        return Err("the Worktree is made and git does not list it as a task".to_string());
                    }
                    // What the project is, but for the branch that the task is on, is as it was.
                    let after = snap_later(lab, &world, built);
                    unchanged_but(&before, &after, &[&format!("refs/heads/{}", done.branch)]).map_err(|why| format!("making a task changed the project: {why}"))
                }
            }
        })();
        or_his(state, "worktree make", verdict)
    });
    matrix.cell("archive", 0, || {
        let Some((path, _)) = made.borrow().clone() else { return Ok(()) };
        let found = worktree::archive(&root, &path, worktree::Mode::Remove);
        let line = match &found {
            Ok(done) => format!("ok: removed {}, branch deleted {}, kept {:?}", done.removed, done.branch_deleted, done.kept),
            Err(words) => format!("refused: {words}"),
        };
        eprintln!("CELL {state} | worktree archive | {line}");
        match &found {
            Err(words) => return Err(format!("a task that nothing was done in could not be archived: {words}")),
            // A disk that does not tell two names that differ in case apart (a Mac's default) has one file for both in the new folder, and git counts
            // it as a change: the task is kept, and says so in a line.
            Ok(done) if !done.removed && state == "case_pair" => {
                return match done.kept.as_deref().and_then(words_trouble) {
                    Some(trouble) => Err(format!("the words of what is kept are {trouble}")),
                    None => Ok(()),
                };
            }
            Ok(done) if !done.removed => return Err(format!("a task that nothing was done in was kept: {:?}", done.kept)),
            Ok(_) => {}
        }
        if path.exists() {
            return Err("it said that the folder is gone and the folder is there".to_string());
        }
        as_it_was("the task is archived")
    });
    end_row(lab, matrix);
}

fn the_worktrees(part: usize, parts: usize) {
    let Some(place) = Place::new(&format!("unhappy-worktrees-{part}")) else { return };
    let lab = Lab::new(&place);
    let plain = base(&lab);
    let pieces = Pieces::new(part, parts);
    for (state, make) in every_state(&lab, &plain) {
        if pieces.mine() && can_be_made(&lab, state) {
            worktree_in(&lab, state, &make());
        }
    }
    lab.finish();
}

pieces!(
    the_worktrees,
    3,
    the_worktree_of_a_task_is_looked_at_planned_made_and_archived_in_every_state_part_1_of_3: 0,
    the_worktree_of_a_task_is_looked_at_planned_made_and_archived_in_every_state_part_2_of_3: 1,
    the_worktree_of_a_task_is_looked_at_planned_made_and_archived_in_every_state_part_3_of_3: 2,
);

/// What an agent does in a turn: it changes a file, makes some in a folder of its own, and takes one away.
fn agent_works(top: &Path) {
    let _ = fs::write(top.join("a.txt"), "the agent was here\n");
    let _ = fs::create_dir_all(top.join("made-by-agent/deep"));
    let _ = fs::write(top.join("made-by-agent/deep/new.txt"), "new\n");
    let _ = fs::remove_file(top.join("b.txt"));
}

/// The temporary indexes that a checkpoint works on, which are gone when it is done: those that are still in git's folder.
fn temp_indexes(lab: &Lab, top: &Path) -> Vec<String> {
    let out = lab.raw(top, &["rev-parse", "--absolute-git-dir"]);
    let dir = String::from_utf8_lossy(&out.stdout).trim().to_string();
    let Ok(entries) = fs::read_dir(&dir) else { return Vec::new() };
    entries.flatten().map(|entry| entry.file_name().to_string_lossy().into_owned()).filter(|name| name.starts_with("cursio-index-")).collect()
}

/// The states that git itself cannot make a work tree of: a checkpoint is refused there, in words.
const CANNOT_ENTER: [&str; 6] = ["bare", "inside_git", "orphan_moved", "orphan_deleted", "core_worktree_missing", "dubious_ownership"];

/// What a checkpoint is asked in one state, in a copy of it: the start of a turn, the end of it after an agent has worked, and the undo of it. A refusal is
/// a line of words, and nothing is left of the work (a temporary index, a lock); a checkpoint changes nothing of the person's, whatever it says; an undo that
/// is done puts back what the agent changed, and one that is not leaves the folder as the agent left it.
/// How many rounds of a fifth of a second a cell that starts git many times is given on top of its floor (`Matrix::cell_costing`). A start of git on a Windows costs the thread that
/// makes it two looks at every program of the machine, which put its group in a job (`os_process::windows_process::hold`): about 40 ms of CPU for each look on a machine that runs a
/// thousand programs, so the undo of a checkpoint, which starts git sixty times, takes seven seconds of CPU where a Mac takes a tenth of one. A Mac is given the one round that `cell` gives.
const STARTS_ROUNDS: u64 = if cfg!(windows) { 60 } else { 1 };

fn checkpoint_in(lab: &Lab, state: &str, built: &Built) {
    let world = lab.copy_world(&built.world);
    let (root, top) = (world.join(&built.root), world.join(&built.top));
    let before = snap(lab, &world, built);
    let limits = checkpoint::Limits { timeout: Duration::from_secs(60), ..checkpoint::Limits::default() };
    let mut matrix = Matrix::new(&format!("{state} | checkpoint"));
    let start: RefCell<Option<checkpoint::Checkpoint>> = RefCell::new(None);
    let end: RefCell<Option<checkpoint::Checkpoint>> = RefCell::new(None);
    let at_start: RefCell<BTreeMap<String, String>> = RefCell::new(BTreeMap::new());
    let files_in = |dir: &Path| {
        let mut found = BTreeMap::new();
        files_of(dir, dir, &mut found);
        found
    };
    let refs = ["refs/cursio/checkpoints/"];
    let nothing_left = || -> Result<(), String> {
        let left = temp_indexes(lab, &top);
        if left.is_empty() { Ok(()) } else { Err(format!("a temporary index is left in git's folder: {left:?}")) }
    };
    matrix.cell("snapshot at the start of a turn", 0, || {
        let verdict = (|| -> Result<(), String> {
            let began = Instant::now();
            let found = checkpoint::snapshot_with(&root, "audit", "1-start", &limits);
            eprintln!(
                "CELL {state} | checkpoint snapshot | {}",
                match &found {
                    Ok(point) => format!("ok: {} left out {:?} notes {:?}", point.short(), point.left_out, point.notes),
                    Err(error) => format!("refused: {error}"),
                }
            );
            if began.elapsed() > HANG {
                return Err(format!("it took {:?}", began.elapsed()));
            }
            match found {
                Ok(point) => *start.borrow_mut() = Some(point),
                Err(error) => {
                    if let Some(trouble) = words_trouble(&error.to_string()) {
                        return Err(format!("the words of the refusal are {trouble}: {:?}", error.to_string()));
                    }
                    // Where git can enter the folder a checkpoint is made, unless a hook of the person's says no.
                    if !CANNOT_ENTER.contains(&state) && !state.starts_with("hook_") {
                        return Err(format!("a checkpoint was refused in a folder that git can enter: {error}"));
                    }
                }
            }
            nothing_left()?;
            let after = snap_later(lab, &world, built);
            unchanged_but(&before, &after, &refs).map_err(|why| format!("a snapshot changed the project: {why}"))
        })();
        or_his(state, "checkpoint snapshot", verdict)
    });
    matrix.cell("snapshot at the end of it", 0, || {
        if start.borrow().is_none() {
            return Ok(());
        }
        *at_start.borrow_mut() = files_in(&top);
        agent_works(&top);
        let worked = snap(lab, &world, built);
        let found = checkpoint::snapshot_with(&root, "audit", "1-end", &limits);
        eprintln!(
            "CELL {state} | checkpoint snapshot end | {}",
            match &found {
                Ok(point) => format!("ok: {} left out {:?} notes {:?}", point.short(), point.left_out, point.notes),
                Err(error) => format!("refused: {error}"),
            }
        );
        match found {
            Ok(point) => *end.borrow_mut() = Some(point),
            Err(error) => return Err(format!("the start of the turn was kept and its end was refused: {error}")),
        }
        nothing_left()?;
        let after = snap_later(lab, &world, built);
        unchanged_but(&worked, &after, &refs).map_err(|why| format!("a snapshot changed the project: {why}"))
    });
    matrix.cell_costing("undo", 0, STARTS_ROUNDS, 3, || {
        let (Some(start), Some(end)) = (start.borrow().clone(), end.borrow().clone()) else { return Ok(()) };
        let worked = files_in(&top);
        let planned = checkpoint::undo_plan(&root, &start, &end, &[]);
        if let Err(error) = &planned
            && let Some(trouble) = words_trouble(&error.to_string())
        {
            return Err(format!("the words of the refusal of a plan are {trouble}: {:?}", error.to_string()));
        }
        if files_in(&top) != worked {
            return Err("the plan of an undo changed the files of the folder".to_string());
        }
        let found = checkpoint::undo(&root, &start, &end, &[]);
        eprintln!(
            "CELL {state} | checkpoint undo | {}",
            match &found {
                Ok(report) => format!(
                    "ok: restored {} deleted {} skipped {:?}",
                    report.restored.len(),
                    report.deleted.len(),
                    report.skipped.iter().map(|one| format!("{} {}", one.path, one.why.word())).collect::<Vec<_>>()
                ),
                Err(error) => format!("refused: {error}"),
            }
        );
        nothing_left()?;
        match found {
            Err(error) => {
                if let Some(trouble) = words_trouble(&error.to_string()) {
                    return Err(format!("the words of the refusal are {trouble}: {:?}", error.to_string()));
                }
                if files_in(&top) != worked {
                    return Err(format!("the undo refused ({error}) and the folder is not as the agent left it"));
                }
                Ok(())
            }
            Ok(report) => {
                let (now, wanted) = (files_in(&top), at_start.borrow().clone());
                let left: Vec<&str> = report.skipped.iter().map(|one| one.path.as_str()).collect();
                let differ: Vec<&String> = wanted
                    .keys()
                    .chain(now.keys())
                    .filter(|name| wanted.get(*name) != now.get(*name) && !left.iter().any(|path| name.trim_end_matches('/') == *path || name.starts_with(&format!("{path}/"))))
                    .take(6)
                    .collect();
                if differ.is_empty() { Ok(()) } else { Err(format!("after the undo these are not as they were at the start of the turn: {differ:?}")) }
            }
        }
    });
    end_row(lab, matrix);
}

fn the_checkpoints(part: usize, parts: usize) {
    let Some(place) = Place::new(&format!("unhappy-checkpoints-{part}")) else { return };
    let lab = Lab::new(&place);
    let plain = base(&lab);
    let pieces = Pieces::new(part, parts);
    for (state, make) in every_state(&lab, &plain) {
        if pieces.mine() && can_be_made(&lab, state) {
            checkpoint_in(&lab, state, &make());
        }
    }
    lab.finish();
}

pieces!(
    the_checkpoints,
    6,
    a_checkpoint_is_made_and_undone_in_every_state_and_says_no_in_words_part_1_of_6: 0,
    a_checkpoint_is_made_and_undone_in_every_state_and_says_no_in_words_part_2_of_6: 1,
    a_checkpoint_is_made_and_undone_in_every_state_and_says_no_in_words_part_3_of_6: 2,
    a_checkpoint_is_made_and_undone_in_every_state_and_says_no_in_words_part_4_of_6: 3,
    a_checkpoint_is_made_and_undone_in_every_state_and_says_no_in_words_part_5_of_6: 4,
    a_checkpoint_is_made_and_undone_in_every_state_and_says_no_in_words_part_6_of_6: 5,
);

// ---- the hooks of a person's, asked of a task's Worktree and of a checkpoint ----------------------------------------------------------

/// The hooks that run when a Worktree is made or a checkpoint is kept (git runs `post-checkout` for `worktree add`, and `reference-transaction` for each
/// ref that is made), by what each does.
const TASK_HOOKS: &[(&str, &str, &str)] = &[
    ("post_checkout_fails", "post-checkout", "echo 'npm install failed' >&2\nexit 1"),
    ("post_checkout_says_5_mb", "post-checkout", "head -c 5242880 /dev/zero | tr '\\0' 'x' >&2\nexit 0"),
    ("post_checkout_reads_its_input", "post-checkout", "cat > /dev/null\nexit 0"),
    ("reference_transaction_fails", "reference-transaction", "echo 'no refs today' >&2\nexit 1"),
    ("reference_transaction_says_5_mb_and_fails", "reference-transaction", "head -c 5242880 /dev/zero | tr '\\0' 'x' >&2\nexit 1"),
    ("post_index_change_fails", "post-index-change", "echo 'index watcher is down' >&2\nexit 1"),
];

fn the_task_hooks(part: usize, parts: usize) {
    let Some(place) = Place::new(&format!("unhappy-task-hooks-{part}")) else { return };
    let lab = Lab::new(&place);
    let plain = base(&lab);
    let built = plain_dirty(&lab, &plain);
    // The project's own config names the folder of the hooks, for the git of `worktree` and `checkpoint` reads the person's global config, not the place's.
    lab.git(&built.world.join("repo"), &["config", "core.hooksPath", &place.dir.join("hooks").display().to_string()]);
    let pieces = Pieces::new(part, parts);
    for (name, hook, script) in TASK_HOOKS {
        if !pieces.mine() {
            continue;
        }
        place.hook(hook, script);
        let state = format!("hook_{name}");
        worktree_in(&lab, &state, &built);
        checkpoint_in(&lab, &state, &built);
        let _ = fs::remove_file(place.dir.join("hooks").join(hook));
    }
    lab.finish();
}

pieces!(
    the_task_hooks,
    2,
    the_hooks_of_a_person_are_asked_of_a_task_s_worktree_and_of_a_checkpoint_part_1_of_2: 0,
    the_hooks_of_a_person_are_asked_of_a_task_s_worktree_and_of_a_checkpoint_part_2_of_2: 1,
);

// ---- a hook that never ends -----------------------------------------------------------------------------------------------------------

/// What tells the first run of a hook that this run only pays the system's first look at the program and the hook ends at once (`hangs`).
#[cfg(unix)]
const HOOK_FIRST_LOOK: &str = "CURSIO_HOOK_FIRST_LOOK";

/// A hook that starts a sleeper, tells its number, and waits for it: what a hook that hangs is. The number is what a test asks the system about.
///
/// The hook is run once here, as a program that does nothing (fix161 t6, b573): the system holds back the first run of a program that it has not
/// seen, one at a time over the whole Mac, and a hook that was written a moment ago waits in that queue for seconds when ten shards of the gate
/// have each written their own; the call that is given three seconds then ends before git has started the hook, the hook's number is never written,
/// and the test said `the hook ran and said its sleeper's number: NotFound` of a hook that had not run yet (twenty-one flaky lines of the gate, two
/// tests). What the call is given its three seconds for is git and the hook's work, and the first look is paid before the call begins.
#[cfg(unix)]
fn hangs(place: &Place, name: &str, pidfile: &Path) {
    place.hook(name, &format!("[ -z \"${HOOK_FIRST_LOOK}\" ] || exit 0\nsleep 600 &\necho $! > '{}'\nwait", pidfile.display()));
    crate::testkit::stage::first_run_with(&place.dir.join("hooks").join(name), |command| {
        command.env(HOOK_FIRST_LOOK, "1");
    });
}

/// The image of the sleeper that `hangs` starts on Windows: a name that is this test's own (the folder of its place is, and the three tests run side by side), so that a
/// sleeper that has to be ended by its image is no other test's.
#[cfg(windows)]
fn sleeper_image(pidfile: &Path) -> PathBuf {
    let place = pidfile.parent().expect("the file is in the place");
    place.join(format!("{}.exe", place.file_name().expect("the place has a name").to_string_lossy()))
}

/// A hook that hangs, on Windows: the same hook, which git runs through the shell that it brings, and a sleeper that is a copy of `ping.exe` under the name of
/// `sleeper_image`, told to wait ten minutes. A program there has no number that a shell can write down (the `$!` of the shell is the shell's own), so the hook writes a word
/// to say that it ran, and the sleeper is told by its image (`sleeper_is_gone`). A sleeper that never started is gone too, so a watcher notes the moment the image is
/// held (`sleeper.seen`) and the test asks for it. The first look of the system at a program that it has not seen is paid before the call begins, as it is for the Unix
/// hook, by running the sleeper once for a single answer.
#[cfg(windows)]
fn hangs(place: &Place, name: &str, pidfile: &Path) {
    use crate::testkit::stage_windows::{copy_of_system_program, first_run_with, runs};
    let image = sleeper_image(pidfile);
    copy_of_system_program(&place.dir, &image.file_name().unwrap().to_string_lossy(), "PING.EXE");
    first_run_with(&image, |command| {
        command.args(["-n", "1", "127.0.0.1"]);
    });
    place.hook(name, &format!("'{}' -n 600 127.0.0.1 > /dev/null &\necho started > '{}'\nwait", slashed(&image), slashed(pidfile)));
    let seen = pidfile.with_file_name("sleeper.seen");
    std::thread::spawn(move || {
        let until = Instant::now() + slack_for(Duration::from_secs(60));
        while Instant::now() < until {
            if runs(&image) {
                let _ = fs::write(&seen, "seen");
                return;
            }
            std::thread::sleep(Duration::from_millis(20));
        }
    });
}

/// What a call that a hook hangs in is given before it is ended: git has to start, read the repository and run the hook inside that time, which is a
/// blink on a quiet Mac and seconds on the runner (nice 10, a load of ten to thirty), so it is stretched by the slack. What the tests pin is that the
/// call is ended for ITS time and takes the hook's sleeper with it, not that the time is three seconds.
#[cfg(unix)]
fn hang_time() -> Duration {
    slack_for(Duration::from_secs(3))
}

/// On Windows git starts its shell for the hook, and the shell the sleeper, and a program that was written a moment ago is looked at by whatever guards the machine, so
/// the call is given more before it is ended than it is on a Unix (a quiet one is far inside either).
#[cfg(windows)]
fn hang_time() -> Duration {
    slack_for(Duration::from_secs(10))
}

/// The number that a hang's sleeper wrote, and whether the sleeper is gone within a few seconds of the call that ended (a process that was killed is
/// let go of by its parent, or by the system, a moment after: the runner's parent is slow to let go, so the few seconds are stretched too). A sleeper
/// that is not gone is ended, so that the test leaves nothing running.
#[cfg(unix)]
fn sleeper_is_gone(pidfile: &Path) -> bool {
    let pid: i32 = fs::read_to_string(pidfile).expect("the hook ran and said its sleeper's number").trim().parse().expect("a number");
    let began = Instant::now();
    loop {
        // SAFETY: the signal 0 is sent to nobody; `kill` only says whether the process is there.
        let there = unsafe { libc::kill(pid, 0) } == 0;
        if !there {
            return true;
        }
        if began.elapsed() > slack_for(Duration::from_secs(5)) {
            // SAFETY: the sleeper of this test, which is left running by the code under test.
            unsafe { libc::kill(pid, libc::SIGKILL) };
            return false;
        }
        std::thread::sleep(Duration::from_millis(50));
    }
}

/// `sleeper_is_gone` on Windows: the hook said that it ran, and the image of the sleeper is let go of within a few seconds of the call that ended (a process that was
/// ended is let go of a moment after, so the few seconds are stretched). A sleeper that is not gone is ended by its image, a name that is this test's own, so that the test
/// leaves nothing running.
#[cfg(windows)]
fn sleeper_is_gone(pidfile: &Path) -> bool {
    use crate::testkit::stage_windows::{runs, system_program};
    assert_eq!(fs::read_to_string(pidfile).expect("the hook ran and said so").trim(), "started");
    assert!(pidfile.with_file_name("sleeper.seen").exists(), "the sleeper was running while the hook waited for it");
    let image = sleeper_image(pidfile);
    let began = Instant::now();
    loop {
        if !runs(&image) {
            return true;
        }
        if began.elapsed() > slack_for(Duration::from_secs(5)) {
            let mut command = crate::os_exec::command(system_program("taskkill.exe"));
            command.args(["/F", "/T", "/IM"]).arg(image.file_name().unwrap()).stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null());
            let _ = command.status();
            return false;
        }
        std::thread::sleep(Duration::from_millis(50));
    }
}

#[test]
fn a_git_of_gitops_that_is_ended_for_its_time_takes_the_hook_that_it_started_with_it() {
    let Some(place) = Place::new("unhappy-hang-gitops") else { return };
    let lab = Lab::new(&place);
    let plain = base(&lab);
    let built = plain_dirty(&lab, &plain);
    let repo = built.world.join("repo");
    let pidfile = place.dir.join("sleeper.pid");
    hangs(&place, "pre-commit", &pidfile);
    let program = disk::git().unwrap();
    let began = Instant::now();
    let found = run(&program, &repo, &["commit", "-q", "-a", "-m", "a hook that hangs"], &[], None, hang_time());
    assert!(matches!(found, Err(Trouble::Timeout)), "a commit with a hook that never ends is ended for its time, not {:?}", found.map(|ran| ran.code));
    assert!(began.elapsed() < slack_for(Duration::from_secs(20)), "it took {:?}", began.elapsed());
    assert!(sleeper_is_gone(&pidfile), "the hook's sleeper is still running after the call was ended");
}

#[test]
fn a_git_of_the_worktrees_that_is_ended_for_its_time_takes_the_hook_that_it_started_with_it() {
    let Some(place) = Place::new("unhappy-hang-worktree") else { return };
    let lab = Lab::new(&place);
    let plain = base(&lab);
    let built = plain_dirty(&lab, &plain);
    let repo = built.world.join("repo");
    lab.git(&repo, &["config", "core.hooksPath", &place.dir.join("hooks").display().to_string()]);
    let pidfile = place.dir.join("sleeper.pid");
    hangs(&place, "pre-commit", &pidfile);
    let began = Instant::now();
    let found = worktree::ask_within(
        &repo,
        &["-c", "user.name=Test", "-c", "user.email=test@example.com", "-c", "commit.gpgsign=false", "commit", "-q", "-a", "-m", "a hook that hangs"],
        hang_time(),
    );
    assert!(found.as_ref().is_err_and(|words| words.contains("did not answer")), "a git whose hook never ends is ended for its time, not {found:?}");
    assert!(began.elapsed() < slack_for(Duration::from_secs(20)), "it took {:?}", began.elapsed());
    assert!(sleeper_is_gone(&pidfile), "the hook's sleeper is still running after the call was ended");
}

#[test]
fn a_hook_that_never_ends_holds_no_checkpoint_because_a_checkpoint_does_not_start_it() {
    let Some(place) = Place::new("unhappy-hang-checkpoint") else { return };
    let lab = Lab::new(&place);
    let plain = base(&lab);
    let built = plain_dirty(&lab, &plain);
    let repo = built.world.join("repo");
    lab.git(&repo, &["config", "core.hooksPath", &place.dir.join("hooks").display().to_string()]);
    let pidfile = place.dir.join("sleeper.pid");
    hangs(&place, "reference-transaction", &pidfile);
    let limits = checkpoint::Limits { timeout: hang_time(), ..checkpoint::Limits::default() };
    let began = Instant::now();
    let found = checkpoint::snapshot_with(&repo, "audit", "1-start", &limits);
    // MENDED to the new fact: a snapshot runs git with the hooks of a person left out (`checkpoint::Git::command`), so a `reference-transaction` that never ends is not started at all. It was ended
    // for its time, and took its sleeper with it; now the checkpoint is made, and the hook has left no sleeper and no word that it ran.
    assert!(found.is_ok(), "a hook that never ends does not hold a checkpoint: {found:?}");
    assert!(began.elapsed() < slack_for(Duration::from_secs(30)), "it took {:?}", began.elapsed());
    assert!(!pidfile.exists(), "the hook of the repository was run for a checkpoint");
}

// ---- a shell that keeps another repository in its variables -----------------------------------------------------------------------------

/// What tells this test binary, started again by the test that follows, which project it works in: where it is set, the test is the child.
const IN_A_SHELL: &str = "CURSIO_UNHAPPY_REPOS_IN_A_SHELL";
const SHELL_TEST: &str = "gitops::unhappy_repos_tests::a_shell_that_keeps_another_repository_in_its_variables_is_not_obeyed_by_a_task_or_a_checkpoint";

/// The child: its own variables name ANOTHER repository (the dotfiles that a shell keeps in `GIT_DIR`, or a repository whose hook started Cursio), and
/// `git -C project` does not override them. What the Changes panel, a task and a checkpoint do is the project's.
fn in_a_shell_of_another_repository(project: &Path) {
    for variable in ["GIT_DIR", "GIT_WORK_TREE", "GIT_INDEX_FILE"] {
        assert!(std::env::var_os(variable).is_some(), "{variable} was given to this process");
    }
    let found = status(project).expect("the Changes panel is asked");
    let names: Vec<&str> = found.files.iter().map(|file| file.path.as_str()).collect();
    assert!(names.contains(&"a.txt") && names.contains(&"u.txt") && !names.contains(&".zshrc"), "the project's files and not the other repository's: {names:?}");
    let shown = diff_in(project, Some("a.txt"), Scope::Unstaged, 3).expect("a diff is asked");
    assert!(shown.contains("a2 changed") && !shown.contains("alias"), "the diff is the project's: {shown}");

    let tasks = project.parent().unwrap().join("tasks");
    let options = worktree::Options { dir: Some(tasks.clone()), cow: Some(false), ..Default::default() };
    let looked = worktree::look(project).expect("the project is looked at");
    let plan = worktree::plan(&looked, "shell-task", None, &options).expect("a task is planned");
    let made = worktree::make_files(&plan).expect("a task is made");
    // (`/tmp` is a link on a Mac: the path that a Worktree is made at is the one that the system gives for it.)
    assert!(made.path.starts_with(crate::os_fs::canonical(&tasks).unwrap()) && made.path.is_dir(), "the task is made where it was planned: {:?}", made.path);
    let listed = worktree::list(project).expect("the tasks are listed");
    assert!(
        listed.iter().any(|one| one.origin == worktree::Origin::Task && crate::os_fs::canonical(&one.path).ok() == crate::os_fs::canonical(&made.path).ok()),
        "the task is in the project's list of them: {listed:?}"
    );
    let done = worktree::archive(project, &made.path, worktree::Mode::Remove).expect("the task is archived");
    assert!(done.removed && done.branch_deleted, "the task and its branch are gone: {done:?}");

    let limits = checkpoint::Limits::default();
    let start = checkpoint::snapshot_with(project, "shell", "1-start", &limits).expect("a checkpoint at the start of a turn");
    fs::write(project.join("a.txt"), "the agent's\n").unwrap();
    fs::write(project.join("agent.txt"), "made by the agent\n").unwrap();
    let end = checkpoint::snapshot_with(project, "shell", "1-end", &limits).expect("a checkpoint at the end of it");
    let report = checkpoint::undo(project, &start, &end, &[]).expect("the turn is undone");
    assert!(!project.join("agent.txt").exists(), "the file that the turn made is taken away: {report:?}");
    assert!(fs::read_to_string(project.join("a.txt")).unwrap().contains("a2 changed"), "the file that the turn changed is back as it was: {report:?}");
}

#[test]
fn a_shell_that_keeps_another_repository_in_its_variables_is_not_obeyed_by_a_task_or_a_checkpoint() {
    if let Some(project) = std::env::var_os(IN_A_SHELL) {
        in_a_shell_of_another_repository(Path::new(&project));
        return;
    }
    let Some(place) = Place::new("unhappy-shell") else { return };
    let lab = Lab::new(&place);
    let plain = base(&lab);
    let built = plain_dirty(&lab, &plain);
    let dotfiles = lab.init(&built.world, "dotfiles");
    lab.write(&dotfiles, ".bashrc", "alias ll='ls -l'\n");
    lab.save(&dotfiles, "dots");
    // Their own work in the middle: a change of a file and a file that git has not met.
    lab.write(&dotfiles, ".bashrc", "alias ll='ls -la'\n");
    lab.write(&dotfiles, ".zshrc", "# new\n");
    let theirs = Built::new(built.world.clone(), "dotfiles", "dotfiles");
    let (mine_before, theirs_before) = (snap(&lab, &built.world, &built), snap(&lab, &built.world, &theirs));

    let mut command = Command::new(std::env::current_exe().unwrap());
    command
        .args(["--test-threads", "1", "--exact", SHELL_TEST])
        .env(IN_A_SHELL, built.world.join("repo"))
        .env("GIT_DIR", dotfiles.join(".git"))
        .env("GIT_WORK_TREE", &dotfiles)
        .env("GIT_INDEX_FILE", dotfiles.join(".git/index"))
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    let child = crate::catalogue::spawn_until(&mut command, Instant::now() + crate::testkit::slack_for(Duration::from_secs(10))).expect("this test binary starts again");
    let out = child.wait_with_output().unwrap();
    let told = format!("{}{}", String::from_utf8_lossy(&out.stdout), String::from_utf8_lossy(&out.stderr));

    assert!(out.status.success(), "the child process failed:\n{told}");
    assert!(told.contains("1 passed; 0 failed"), "the child ran no test of this name, so it checked nothing:\n{told}");
    let theirs_after = snap(&lab, &built.world, &theirs);
    assert!(theirs_before == theirs_after, "the repository that the variables named was changed: {}", what_differs(&theirs_before, &theirs_after));
    // The project is as it was, but for the checkpoints that its own git folder keeps.
    let mine_after = snap(&lab, &built.world, &built);
    unchanged_but(&mine_before, &mine_after, &["refs/cursio/"]).expect("the project is as it was after a task and a turn that were made and taken back");
}

// ---- a person's own environment: their git config and their language, asked of a task and of a checkpoint -----------------------------------

const IN_A_CONFIG: &str = "CURSIO_UNHAPPY_REPOS_IN_A_CONFIG";

/// A git of the test's own, in a folder: it reads nothing of the person who runs the tests, whatever the environment of this process says.
fn plain_git(dir: &Path, args: &[&str]) -> String {
    let mut command = Command::new(crate::disk::git().expect("git is here"));
    command.args(["-c", "user.name=Test", "-c", "user.email=test@example.invalid"]).args(args).current_dir(dir).stdin(Stdio::null());
    crate::testkit::git::hermetic(&mut command);
    String::from_utf8_lossy(&command.output().unwrap().stdout).into_owned()
}

/// What a task and a checkpoint do in one project, a line for each call: the lines are what a person's own config must not change. A task that has a file
/// that git has not met is kept, and the file with it, whatever the person has told git to show. A call that did not do what it must ends the lines with
/// `WRONG`, and why.
fn the_task_side_in(project: &Path, tasks: &Path) -> Vec<String> {
    let mut said = Vec::new();
    if let Err(why) = the_task_side_into(project, tasks, &mut said) {
        said.push(format!("WRONG: {why}"));
    }
    said
}

/// The files of a folder with their bytes, the line ends of which are one: a person who has `core.autocrlf` has a file put back as git writes it out (CRLF),
/// and a checkpoint does as git does (`undo_puts_a_file_back_with_the_line_ends_that_core_autocrlf_asks_for`).
fn bytes_in(dir: &Path) -> BTreeMap<String, Vec<u8>> {
    let mut names = BTreeMap::new();
    files_of(dir, dir, &mut names);
    let mut found = BTreeMap::new();
    for name in names.keys().filter(|name| !name.ends_with('/')) {
        let Ok(bytes) = fs::read(dir.join(name)) else { continue };
        let mut plain = Vec::with_capacity(bytes.len());
        for (at, byte) in bytes.iter().enumerate() {
            if !(*byte == b'\r' && bytes.get(at + 1) == Some(&b'\n')) {
                plain.push(*byte);
            }
        }
        found.insert(name.clone(), plain);
    }
    found
}

fn the_task_side_into(project: &Path, tasks: &Path, said: &mut Vec<String>) -> Result<(), String> {
    let before = bytes_in(project);
    let options = worktree::Options { dir: Some(tasks.to_path_buf()), cow: Some(false), ..Default::default() };
    let looked = worktree::look(project).map_err(|words| format!("the project is not looked at: {words}"))?;
    said.push(format!("look: on {:?}, {} branches", looked.branch, looked.branches.len()));
    let plan = worktree::plan(&looked, "audit-task", None, &options).map_err(|words| format!("no plan: {words}"))?;
    said.push(format!("plan: {} from {}", plan.branch, plan.base));
    let made = worktree::make_files(&plan).map_err(|words| format!("no task: {words}"))?;
    said.push(format!("make: {} notes {:?}", made.branch, made.notes));
    fs::write(made.path.join("agent.txt"), "new\n").unwrap();
    let kept = worktree::archive(project, &made.path, worktree::Mode::Remove).map_err(|words| format!("a task that has work is refused: {words}"))?;
    said.push(format!("archive of a task that has work: removed {} kept {:?}", kept.removed, kept.kept));
    if kept.removed || !made.path.join("agent.txt").exists() {
        return Err(format!("a task that has a file that git has not met was removed: {kept:?}"));
    }
    fs::remove_file(made.path.join("agent.txt")).unwrap();
    let done = worktree::archive(project, &made.path, worktree::Mode::Remove).map_err(|words| format!("a task that has nothing is refused: {words}"))?;
    said.push(format!("archive: removed {} branch deleted {} kept {:?}", done.removed, done.branch_deleted, done.kept));

    let limits = checkpoint::Limits::default();
    let start = checkpoint::snapshot_with(project, "audit", "1-start", &limits).map_err(|error| format!("no checkpoint at the start of a turn: {error}"))?;
    said.push(format!("snapshot: left out {:?} notes {:?}", start.left_out, start.notes));
    agent_works(project);
    let end = checkpoint::snapshot_with(project, "audit", "1-end", &limits).map_err(|error| format!("no checkpoint at the end of it: {error}"))?;
    let report = checkpoint::undo(project, &start, &end, &[]).map_err(|error| format!("the turn is not undone: {error}"))?;
    said.push(format!(
        "undo: restored {} deleted {} skipped {:?}",
        report.restored.len(),
        report.deleted.len(),
        report.skipped.iter().map(|one| format!("{} {}", one.path, one.why.word())).collect::<Vec<_>>()
    ));
    if bytes_in(project) != before {
        return Err("after the undo the folder is not as it was before the turn".to_string());
    }
    Ok(())
}

/// The child's own folder for each run, and the files of the person that it reads: where a run is made, the global config that it reads and the identity that goes in it.
struct Own {
    global: PathBuf,
    identity: &'static str,
    scratch: PathBuf,
}

impl Own {
    fn of(world: &Path) -> Own {
        let home = PathBuf::from(std::env::var_os("HOME").expect("the parent gave this process a home"));
        Own { global: home.join("gitconfig"), identity: "[user]\n\tname = Test\n\temail = test@example.invalid\n", scratch: world.parent().unwrap().join("runs") }
    }

    /// A copy of the world to run in, named `name`.
    fn copy_of(&self, world: &Path, name: &str) -> PathBuf {
        let to = self.scratch.join(name);
        copy_tree(world, &to);
        rebase_paths(&to, &world.display().to_string(), &to.display().to_string());
        #[cfg(windows)]
        {
            rebase_paths(&to, &slashed(world), &slashed(&to));
            rebase_paths(&to, &escaped(world), &escaped(&to));
        }
        to
    }

    /// The git config of the person is this file, for what this process starts from now on.
    fn config_is(&self, text: &str) {
        fs::write(&self.global, text).unwrap();
        // SAFETY: this process was started for this one test and nothing else runs in it, so nothing reads the environment while it changes.
        unsafe { std::env::set_var("GIT_CONFIG_GLOBAL", &self.global) };
    }
}

/// The child: its home and its language and, one after the other, the git configs of `CONFIGS` that this piece takes, are a person's own. The plainest config is
/// the control, which every piece asks: what a task and a checkpoint do with each other config is what they do with it.
fn in_a_person_s_own_environment(world: &Path, part: usize, parts: usize) {
    let own = Own::of(world);
    let pieces = Pieces::new(part, parts);
    let mut found: Vec<(String, Vec<String>)> = Vec::new();
    for (number, (name, more)) in [("config_plainest", "")].iter().chain(CONFIGS.iter()).enumerate() {
        if number > 0 && !pieces.mine() {
            continue;
        }
        let who = *name != "use_config_only_and_no_name";
        own.config_is(&format!("{}{more}", if who { own.identity } else { "" }));
        let copy = own.copy_of(world, &format!("run{number}"));
        eprintln!("CONFIG {name}");
        found.push((name.to_string(), the_task_side_in(&copy.join("repo"), &copy.join("tasks"))));
    }
    let control = found[0].1.clone();
    assert!(!control.iter().any(|line| line.starts_with("WRONG")), "the plainest config: {control:?}");
    let differ: Vec<String> = found[1..].iter().filter(|(_, lines)| *lines != control).map(|(name, lines)| format!("{name}: {lines:?}")).collect();
    assert!(differ.is_empty(), "these configs changed what a task or a checkpoint does (the plainest config gives {control:?}):\n{}", differ.join("\n"));
}

/// The child: every git that Cursio starts is told `LC_ALL=C` whatever the person's language is (a hook says what it was told: this git, as Apple's, has no words
/// of another language to show it by), and a task and a checkpoint are as they are in it.
fn in_a_person_s_language(world: &Path) {
    let own = Own::of(world);
    own.config_is(own.identity);
    let copy = own.copy_of(world, "language");
    let project = copy.join("repo");
    let log = own.scratch.join("language.log");
    let hooks = copy.join("hooks");
    fs::create_dir_all(&hooks).unwrap();
    let names = ["pre-commit", "post-checkout", "reference-transaction"];
    for name in names {
        let path = hooks.join(name);
        fs::write(&path, format!("#!/bin/sh\necho \"{name} LC_ALL=$LC_ALL LANG=$LANG\" >> '{}'\nexit 0\n", log.display())).unwrap();
        // Git on Windows runs a hook through its own shell, which reads the first line, so the file needs no mode there (and has none to give).
        #[cfg(unix)]
        fs::set_permissions(&path, std::os::unix::fs::PermissionsExt::from_mode(0o755)).unwrap();
    }
    plain_git(&project, &["config", "core.hooksPath", &hooks.display().to_string()]);
    let lines = the_task_side_in(&project, &copy.join("tasks"));
    assert!(!lines.iter().any(|line| line.starts_with("WRONG")), "with hooks that tell their language: {lines:?}");
    commit(&project, "a commit made in the language of the person", false).expect("a commit is made");
    let told = fs::read_to_string(&log).expect("the hooks ran");
    for name in names {
        let lines: Vec<&str> = told.lines().filter(|line| line.starts_with(name)).collect();
        assert!(!lines.is_empty(), "the hook {name} did not run:\n{told}");
        assert!(lines.iter().all(|line| line.contains("LC_ALL=C ")), "a git was not told LC_ALL=C by {name}:\n{told}");
    }
}

/// A test of a person's own environment: the test binary is started again for the test `test`, with the person's home and language, and the child (`child`)
/// is what runs in it. The parent makes the world that the child works on, and says whether the child passed.
fn in_a_person_s_environment(test: &str, place_name: &str, child: &dyn Fn(&Path)) {
    if let Some(world) = std::env::var_os(IN_A_CONFIG) {
        child(Path::new(&world));
        return;
    }
    let Some(place) = Place::new(place_name) else { return };
    let lab = Lab::new(&place);
    let plain = base(&lab);
    let built = plain_dirty(&lab, &plain);
    let home = place.dir.join("person");
    fs::create_dir_all(&home).unwrap();
    let mut command = Command::new(std::env::current_exe().unwrap());
    command
        .args(["--test-threads", "1", "--exact", test])
        .env(IN_A_CONFIG, &built.world)
        .env("HOME", &home)
        .env("GIT_CONFIG_NOSYSTEM", "1")
        .env_remove("GIT_CONFIG_GLOBAL")
        .env_remove("LC_ALL")
        .env("LANG", "ru_RU.UTF-8")
        .env("LC_MESSAGES", "ru_RU.UTF-8")
        .env("LANGUAGE", "ru")
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    let child = crate::catalogue::spawn_until(&mut command, Instant::now() + crate::testkit::slack_for(Duration::from_secs(10))).expect("this test binary starts again");
    let out = child.wait_with_output().unwrap();
    let told = format!("{}{}", String::from_utf8_lossy(&out.stdout), String::from_utf8_lossy(&out.stderr));
    assert!(out.status.success(), "the child process failed:\n{told}");
    assert!(told.contains("1 passed; 0 failed"), "the child ran no test of this name, so it checked nothing:\n{told}");
}

/// The tests of the configs of a person, dealt into `$parts` pieces (the plainest config, and the configs that come to the turn of each), each in a child of
/// its own.
macro_rules! person_pieces {
    ($parts:literal, $($name:ident: $part:literal),+ $(,)?) => {
        const _: () = {
            let listed = [$($part),+];
            assert!(listed.len() == $parts);
            let mut at = 0;
            while at < listed.len() {
                assert!(listed[at] == at);
                at += 1;
            }
        };
        $(
            #[test]
            fn $name() {
                let test = concat!("gitops::unhappy_repos_tests::", stringify!($name));
                in_a_person_s_environment(test, &format!("unhappy-person-{}", $part), &|world| in_a_person_s_own_environment(world, $part, $parts));
            }
        )+
    };
}

// Six tests of the configs, each of every sixth one, and one of the language: all of them in one test took 38 seconds alone and was one of the longest of the gate.
person_pieces!(
    6,
    what_a_person_has_in_their_git_config_does_not_change_what_a_task_or_a_checkpoint_does_part_1_of_6: 0,
    what_a_person_has_in_their_git_config_does_not_change_what_a_task_or_a_checkpoint_does_part_2_of_6: 1,
    what_a_person_has_in_their_git_config_does_not_change_what_a_task_or_a_checkpoint_does_part_3_of_6: 2,
    what_a_person_has_in_their_git_config_does_not_change_what_a_task_or_a_checkpoint_does_part_4_of_6: 3,
    what_a_person_has_in_their_git_config_does_not_change_what_a_task_or_a_checkpoint_does_part_5_of_6: 4,
    what_a_person_has_in_their_git_config_does_not_change_what_a_task_or_a_checkpoint_does_part_6_of_6: 5,
);

#[test]
fn what_a_person_has_in_their_language_does_not_change_what_a_task_or_a_checkpoint_does() {
    let test = "gitops::unhappy_repos_tests::what_a_person_has_in_their_language_does_not_change_what_a_task_or_a_checkpoint_does";
    in_a_person_s_environment(test, "unhappy-person-language", &in_a_person_s_language);
}

// ---- a folder that git says is of another owner ------------------------------------------------------------------------------------------

const OF_ANOTHER: &str = "CURSIO_UNHAPPY_REPOS_OF_ANOTHER_OWNER";
const OWNER_TEST: &str = "gitops::unhappy_repos_tests::a_folder_that_git_says_is_of_another_owner_is_met_in_words_by_every_call";

/// The child: the project is made, and then git is told (as git's own tests tell it, `GIT_TEST_ASSUME_DIFFERENT_OWNER`) that its folder is of another person: it
/// says `detected dubious ownership` to every call, as it does to a person whose project was made by another user, or by the system. Every call of the window,
/// of a task and of a checkpoint is asked, and each says no in a line, and does nothing to the folder.
fn in_a_folder_of_another_owner() {
    let Some(place) = Place::new("unhappy-owner") else { return };
    let lab = Lab::new(&place);
    let plain = base(&lab);
    let built = plain_dirty(&lab, &plain);
    // SAFETY: this process was started for this one test and nothing else runs in it, so nothing reads the environment while it changes.
    unsafe { std::env::set_var("GIT_TEST_ASSUME_DIFFERENT_OWNER", "1") };
    let found = through(&lab, "dubious_ownership", &built);
    for (call, said) in &found {
        // (A call that is not confirmed is refused before git is asked anything, and the author is read from the config: no repository is needed for it.)
        if matches!(*call, "discard_unasked" | "author") {
            continue;
        }
        let verdict = if matches!(said, Said::Refused(words) if words.contains("dubious ownership")) {
            Ok(())
        } else {
            Err(format!("{} where git says the folder is of another owner", said.line()))
        };
        if let Err(why) = or_his("dubious_ownership words", call, verdict) {
            lab.failed.borrow_mut().push(format!("dubious_ownership x {call}: {why}"));
        }
    }
    worktree_in(&lab, "dubious_ownership", &built);
    checkpoint_in(&lab, "dubious_ownership", &built);
    lab.finish();
}

#[test]
fn a_folder_that_git_says_is_of_another_owner_is_met_in_words_by_every_call() {
    if std::env::var_os(OF_ANOTHER).is_some() {
        in_a_folder_of_another_owner();
        return;
    }
    let mut command = Command::new(std::env::current_exe().unwrap());
    command.args(["--test-threads", "1", "--exact", OWNER_TEST]).env(OF_ANOTHER, "1").stdin(Stdio::null()).stdout(Stdio::piped()).stderr(Stdio::piped());
    let child = crate::catalogue::spawn_until(&mut command, Instant::now() + crate::testkit::slack_for(Duration::from_secs(10))).expect("this test binary starts again");
    let out = child.wait_with_output().unwrap();
    let told = format!("{}{}", String::from_utf8_lossy(&out.stdout), String::from_utf8_lossy(&out.stderr));
    // What it said of the project is in the table that the child printed: the lines of the cells are this test's own evidence, and are kept in the log.
    for line in told.lines().filter(|line| line.starts_with("CELL dubious_ownership") || line.starts_with("MATRIX dubious_ownership") || line.starts_with("HIS dubious_ownership")) {
        eprintln!("{line}");
    }
    assert!(out.status.success(), "the child process failed:\n{}", crate::graphemes::tail(&told, 4000));
    assert!(told.contains("1 passed; 0 failed"), "the child ran no test of this name, so it checked nothing:\n{}", crate::graphemes::head(&told, 3000));
}

// ---- a file of a hundred and twenty megabytes ------------------------------------------------------------------------------------------

#[test]
fn a_file_of_a_hundred_and_twenty_megabytes_is_looked_at_staged_and_left_out_of_a_checkpoint_within_bounds() {
    let Some(place) = Place::new("unhappy-big") else { return };
    let lab = Lab::new(&place);
    let world = lab.folder();
    let repo = lab.init(&world, "repo");
    lab.write(&repo, "small.txt", "small\n");
    // Ten million lines of thirteen bytes: some 130 MB of text, which git reads line by line; then the same with one line changed in place.
    let mut text = Vec::with_capacity(10_000_000 * 13);
    for number in 0..10_000_000u32 {
        text.extend_from_slice(format!("line {number:07}\n").as_bytes());
    }
    fs::write(repo.join("big.txt"), &text).unwrap();
    lab.save(&repo, "one");
    let at = 5_000_000 * 13;
    text[at..at + 4].copy_from_slice(b"LINE");
    fs::write(repo.join("big.txt"), &text).unwrap();
    fs::write(repo.join("new-big.txt"), &text).unwrap();
    drop(text);
    // A file that is all zero bytes is binary to git; the disk holds it as a hole, so it costs a test nothing to make.
    fs::File::create(repo.join("zeros.bin")).unwrap().set_len(120 << 20).unwrap();
    let size = fs::metadata(repo.join("big.txt")).unwrap().len();
    assert!(size > 100 << 20, "the file is {size} bytes");
    let mut matrix = Matrix::new("a file of 120 MB");
    let said = |what: &str, began: Instant| eprintln!("CELL a file of 120 MB | {what} | {:?}", began.elapsed());
    matrix.cell("status names the three", size, || {
        let began = Instant::now();
        let found = status(&repo).map_err(|error| error.to_string())?;
        said("status", began);
        let names: Vec<&str> = found.files.iter().map(|file| file.path.as_str()).collect();
        for name in ["big.txt", "new-big.txt", "zeros.bin"] {
            if !names.contains(&name) {
                return Err(format!("{name} is not among {names:?}"));
            }
        }
        Ok(())
    });
    matrix.cell("the diff of a line of it is a line", size, || {
        let began = Instant::now();
        let text = diff_in(&repo, Some("big.txt"), Scope::Unstaged, 3).map_err(|error| error.to_string())?;
        said("diff", began);
        if !text.contains("+LINE 5000000") || text.len() > 4096 {
            return Err(format!("the diff is {} bytes: {}", text.len(), crate::graphemes::head(&text, 200)));
        }
        Ok(())
    });
    matrix.cell("a hunk of it is staged and taken out again", size, || {
        let began = Instant::now();
        let found = hunks(&repo, "big.txt", Scope::Unstaged).map_err(|error| error.to_string())?;
        let [one] = found.as_slice() else { return Err(format!("{} hunks", found.len())) };
        stage_hunk(&repo, "big.txt", &one.head).map_err(|error| error.to_string())?;
        said("stage_hunk", began);
        let staged = hunks(&repo, "big.txt", Scope::Staged).map_err(|error| error.to_string())?;
        let [two] = staged.as_slice() else { return Err(format!("{} staged hunks", staged.len())) };
        unstage_hunk(&repo, "big.txt", &two.head).map_err(|error| error.to_string())?;
        said("unstage_hunk", began);
        Ok(())
    });
    matrix.cell("the new ones are staged, committed and taken back", size, || {
        let began = Instant::now();
        stage(&repo, &["new-big.txt".to_string(), "zeros.bin".to_string()]).map_err(|error| error.to_string())?;
        said("stage", began);
        commit(&repo, "two big ones", false).map_err(|error| error.to_string())?;
        said("commit", began);
        let undone = undo_last_commit(&repo).map_err(|error| error.to_string())?;
        said("undo_last_commit", began);
        if undone.short.is_empty() {
            return Err("the commit that was taken back says nothing".to_string());
        }
        Ok(())
    });
    matrix.cell("what the branch changed is counted within a bound", size, || {
        let began = Instant::now();
        let changes = branch_changes(&repo).map_err(|error| error.to_string())?;
        said("branch_changes", began);
        if changes.files.len() > 10 {
            return Err(format!("{} files", changes.files.len()));
        }
        Ok(())
    });
    matrix.cell("a checkpoint leaves the three out and an undo does not touch them", size, || {
        let began = Instant::now();
        let limits = checkpoint::Limits { timeout: Duration::from_secs(120), ..checkpoint::Limits::default() };
        let start = checkpoint::snapshot_with(&repo, "audit", "1-start", &limits).map_err(|error| error.to_string())?;
        said("snapshot", began);
        let mut left = start.left_out.clone();
        left.sort();
        if left != ["big.txt", "new-big.txt", "zeros.bin"] {
            return Err(format!("left out: {left:?}"));
        }
        // The agent adds a line to the big file and a small file of its own.
        let mut grown = fs::read(repo.join("big.txt")).unwrap();
        grown.extend_from_slice(b"the agent's line\n");
        fs::write(repo.join("big.txt"), &grown).unwrap();
        fs::write(repo.join("agent.txt"), "the agent's file\n").unwrap();
        let end = checkpoint::snapshot_with(&repo, "audit", "1-end", &limits).map_err(|error| error.to_string())?;
        let report = checkpoint::undo(&repo, &start, &end, &[]).map_err(|error| error.to_string())?;
        said("undo", began);
        if repo.join("agent.txt").exists() {
            return Err("the agent's small file is still there".to_string());
        }
        if fs::read(repo.join("big.txt")).unwrap() != grown {
            return Err("the big file was written by the undo".to_string());
        }
        // (A file that both checkpoints left out is in no difference between them, so it is in no list of what was left: it is the checkpoint that says it.)
        if report.skipped.iter().any(|one| one.why != checkpoint::Why::LeftOut) {
            return Err(format!("the undo left something else: {:?}", report.skipped));
        }
        Ok(())
    });
    end_row(&lab, matrix);
    lab.finish();
}
