//! What is on a disk, as the files of a project need it: what a folder has, which
//! folder a project is, which branch it is on, and every file of it.
//!
//! None of it is for a window: a computer with no screen answers for a window on
//! another one (see `far`), and a window asks of its own disk the same way.

use ignore::Match;
use ignore::gitignore::{Gitignore, GitignoreBuilder};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::ffi::OsStr;
use std::io::Read;
use std::path::{Path, PathBuf};
use std::process::Stdio;
#[cfg(not(any(test, test_support)))]
use std::sync::{Mutex, OnceLock, PoisonError};
use std::time::{Duration, Instant};

/// The most that is listed of one folder: a folder with more has the rest
/// said as a number.
pub const MOST: usize = 1500;

/// How many entries of one folder are looked at, in all. A folder that has more (a spool of a million files) is still read to its end, so that the number past
/// the last row is its own, but what is past this is only counted: its names are not turned into text, asked of the ignore files or sorted.
const MOST_LOOKED_AT: usize = 100_000;

/// How long the reading of one folder's names may take, in all: a folder that is not read to its end by then has the rest left out (what is past the last row is counted only as far as it was read), and is
/// said to be large (`with_large`).
const LIST_TIME: Duration = Duration::from_secs(2);

/// How long the walk that lists the files of a project may take, in all: a walk that is not done by then ends with the files it has found, and the project is said to be large.
const INDEX_TIME: Duration = Duration::from_secs(3);

/// How many entries are read between two looks at the clock.
const CLOCK_EVERY: usize = 1024;

/// How many large folders are kept to be said: a person has only so many.
const LARGE_KEPT: usize = 64;

/// Works on the folders that a walk or a reading of names gave up before its end, for the time it took or for the number of files, and that nobody has said so of yet. The walks are made on threads of their own and
/// the window that says it is another thread, so this is the process's; a test has its own, since tests that run side by side must not take each other's. The window takes the folders out with
/// `with_large(std::mem::take)`, and says of each, once and quietly, that only part of it is listed.
#[cfg(not(any(test, test_support)))]
pub fn with_large<R>(work: impl FnOnce(&mut Vec<PathBuf>) -> R) -> R {
    static LARGE: OnceLock<Mutex<Vec<PathBuf>>> = OnceLock::new();
    work(&mut LARGE.get_or_init(Mutex::default).lock().unwrap_or_else(PoisonError::into_inner))
}

#[cfg(any(test, test_support))]
pub fn with_large<R>(work: impl FnOnce(&mut Vec<PathBuf>) -> R) -> R {
    thread_local! {
        static LARGE: std::cell::RefCell<Vec<PathBuf>> = const { std::cell::RefCell::new(Vec::new()) };
    }
    LARGE.with(|large| work(&mut large.borrow_mut()))
}

/// Notes that `folder` is large: what is listed of it is a part. Once for each folder, until it is taken.
pub fn note_large(folder: &Path) {
    with_large(|large| {
        if large.len() < LARGE_KEPT && !large.iter().any(|known| known == folder) {
            large.push(folder.to_path_buf());
        }
    });
}

/// What is never listed, whatever the ignore files say.
const NEVER: &[&str] = &[".git", ".DS_Store"];

/// One file or folder.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Entry {
    pub path: PathBuf,
    pub name: String,
    /// A folder, or a link to a folder that is opened as one (`link_in`): its own listing is read when it is opened, one level at a time.
    pub dir: bool,
    /// A link: a symbolic link, or on Windows a junction. A link to a folder is a `dir` too, unless it leads back to a folder that its row is in (or to one above that): it would only go
    /// round, so it stays a row that does not open, and the row has to say that it is a link.
    pub link: bool,
    /// Where a link points, as the link says it (`std::fs::read_link`: what was written, a path from the link's own folder or a whole one), for the row to show. None for what is no
    /// link and for a link that cannot be read.
    pub target: Option<String>,
    /// What the ignore files of the project leave out (`target`, `node_modules`, a log): it is listed only where the listing was asked to show such things, and then it is told apart so
    /// that a row can be drawn quieter. A folder is listed itself and read only when it is opened.
    pub ignored: bool,
}

/// What was found in a folder.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Listing {
    pub entries: Vec<Entry>,
    /// How many there were past the last one that is kept.
    pub more: usize,
    /// Why the folder could not be opened, when it could not (a folder that is shut to this person, a disk that does not answer): what it holds is not
    /// known, and a tree that drew it as empty would say what is not true.
    pub shut: Option<std::io::ErrorKind>,
}

/// What is in a folder, as `git` would list it: folders first, then files,
/// each by name. A folder that cannot be read has nothing in it, and says why it could not be opened (`Listing::shut`).
///
/// Only this folder is opened, and none of the folders in it: a walk of the
/// `ignore` crate opens every folder it comes to (the depth it is told to stop
/// at is looked at after), and for a home folder that is Desktop, Documents,
/// Downloads and the rest, each of which a Mac makes the user let Cursio into,
/// with the window waiting for the answer.
pub fn list(dir: &Path) -> Listing {
    list_with(dir, false)
}

/// What is in a folder, with what the ignore files leave out listed too when `show_ignored` says so (the key `show_ignored_files`): the
/// same order, the same most, and still not `.git` or `.DS_Store`. What they leave out is marked (`Entry::ignored`). With it off this is [`list`].
pub fn list_with(dir: &Path, show_ignored: bool) -> Listing {
    list_within(dir, show_ignored, MOST_LOOKED_AT)
}

/// [`list_with`] that looks at no more than `looked_at` entries of the folder: the rest are counted into `more`, ignore files or not.
fn list_within(dir: &Path, show_ignored: bool, looked_at: usize) -> Listing {
    list_in_time(dir, show_ignored, looked_at, LIST_TIME)
}

/// [`list_within`] that reads the folder for no longer than `time`: a folder that is not read to its end by then has the rest left out, and is noted as a large one (`with_large`). The clock is looked at once in
/// `CLOCK_EVERY` entries, so a folder of fewer is always read whole.
fn list_in_time(dir: &Path, show_ignored: bool, looked_at: usize, time: Duration) -> Listing {
    let found = match std::fs::read_dir(dir) {
        Ok(found) => found,
        Err(error) => return Listing { entries: Vec::new(), more: 0, shut: Some(error.kind()) },
    };
    // The ignore files are read in either case: what they leave out is not listed, or it is listed and marked.
    let rules = Rules::of(dir);
    let mut entries: Vec<Entry> = Vec::new();
    let (mut seen, mut past) = (0usize, 0usize);
    let began = Instant::now();
    // The folders that a link of this one may not lead to (`folders_above`): worked out for the first link that leads to a folder, and not at all in a folder that has none.
    let mut above: Option<Vec<PathBuf>> = None;
    for found in found.flatten() {
        if seen > 0 && seen % CLOCK_EVERY == 0 && began.elapsed() >= time {
            note_large(dir);
            break;
        }
        seen += 1;
        if seen > looked_at {
            past += 1;
            continue;
        }
        // The ignore files are asked about the name that the disk has: the text of it, which the row shows, has a mark in the place of a byte that is no letter.
        let on_disk = found.file_name();
        let name = on_disk.to_string_lossy().into_owned();
        if NEVER.contains(&name.as_str()) {
            continue;
        }
        // A link is told by what the system says it is (a junction is one too), and not by what it leads to. The ignore files are asked as git asks them, which sees a link to a folder as a
        // file, so that the line `build/` does not leave out a link that is named `build`; what the row shows is a folder, where the link leads to one that it may open.
        let kind = found.file_type().ok();
        let is_dir = kind.is_some_and(|kind| kind.is_dir());
        // What the lines name is not listed unless asked for. What is in a folder that is left out is listed as it always was, and is marked as what it is.
        // (Inside a folder that is left out, with such things listed, the lines are not asked: a folder of a million files is not matched name by name to be told what it is already.)
        let named = (show_ignored && rules.inherited) || rules.leaves_out(&on_disk, is_dir);
        if named && !show_ignored {
            continue;
        }
        let ignored = named || rules.inherited;
        let link = kind.is_some_and(|kind| kind.is_symlink());
        let (opens, target) = if link { link_in(&found.path(), dir, &rules.base, &mut above) } else { (is_dir, None) };
        entries.push(Entry { path: found.path(), name, dir: opens, link, target, ignored });
    }
    // By name as a dictionary has the names, `ё` beside `е` (`fold::order_key`); what stands alike keeps the order the folder gave.
    entries.sort_by_cached_key(|a| (!a.dir, crate::fold::order_key(&a.name)));
    let more = entries.len().saturating_sub(MOST) + past;
    entries.truncate(MOST);
    Listing { entries, more, shut: None }
}

/// How many folders above a listed folder are looked at for a link that leads back (`folders_above`): a path is not deeper than this in practice, and the number keeps a hostile one from costing more.
const MOST_ABOVE: usize = 64;

/// What a link in the listing of `dir` is: whether it opens as a folder, and where it points as it says it. A link opens when it leads to a folder and that folder is none of those
/// that the listing is in (`above`): a link to one of them would show the same folder again under itself, and opened one level at a time it would never come to an end. One that leads
/// to a file, to nothing, or back, is a row that does not open. `base` is `dir` as it really is. `above` is worked out when the first link that leads to a folder asks for it.
fn link_in(path: &Path, dir: &Path, base: &Path, above: &mut Option<Vec<PathBuf>>) -> (bool, Option<String>) {
    // What was written in the link is what a person knows it by: it is not turned into the real path, and a Windows junction's long spelling is the short one.
    let target = std::fs::read_link(path).ok().map(|to| crate::os_fs::plain(&to).to_string_lossy().into_owned());
    let leads_to_folder = std::fs::metadata(path).is_ok_and(|meta| meta.is_dir());
    if !leads_to_folder {
        return (false, target);
    }
    let Ok(end) = crate::os_fs::canonical(path) else { return (false, target) };
    let way = above.get_or_insert_with(|| folders_above(dir, base));
    (!way.contains(&end), target)
}

/// The folders that a link in the listing of `dir` may not lead to: `dir` itself and every folder above it as the disk has them (`base` is `dir` as it really is), and every folder above it
/// as its path says it, each as the disk has it: a path that came through a link is over its folder another way as well, and a link that leads back to that goes round just the same.
fn folders_above(dir: &Path, base: &Path) -> Vec<PathBuf> {
    let mut way: Vec<PathBuf> = base.ancestors().map(Path::to_path_buf).collect();
    for above in dir.ancestors().take(MOST_ABOVE) {
        if let Ok(real) = crate::os_fs::canonical(above)
            && !way.contains(&real)
        {
            way.push(real);
        }
    }
    way
}

/// What the ignore files of a folder, and of every folder above it, leave out
/// of it: the way `ripgrep` and `git` read them (`.ignore`, `.gitignore` and
/// `.git/info/exclude`), and a `.gitignore` above counts when the folder is not
/// in a repository too.
struct Rules {
    /// The folder, as it really is (a link is followed to where it goes).
    base: PathBuf,
    /// The files of the folder first, then those of the one above it, up to the root of the disk.
    levels: Vec<Level>,
    /// The folder is itself left out, or is in a folder that is, inside its repository: what it holds is left out with it, whatever the lines say of its names (git does not look into a
    /// folder it leaves out, and a later line cannot take a file of it back).
    inherited: bool,
}

/// The ignore files of one folder.
struct Level {
    ignore: Gitignore,
    git: Gitignore,
    exclude: Gitignore,
}

impl Rules {
    fn of(dir: &Path) -> Rules {
        let base = crate::os_fs::canonical(dir).unwrap_or_else(|_| dir.to_path_buf());
        let levels = base.ancestors().map(Level::at).collect();
        let mut rules = Rules { base, levels, inherited: false };
        rules.inherited = rules.inside_a_left_out_folder();
        rules
    }

    /// Whether the ignore files leave out what has this name in the folder.
    fn leaves_out(&self, name: &OsStr, is_dir: bool) -> bool {
        self.says_left_out(0, &self.base.join(name), is_dir)
    }

    /// Whether the folder, or a folder on the way up to the root of its repository, is left out by the ignore files that stand over it (the repository's root is never left out by its own
    /// lines). A folder that no repository holds has none that git would leave out, and this is false for it.
    fn inside_a_left_out_folder(&self) -> bool {
        let Some(top) = self.base.ancestors().find(|folder| folder.join(".git").exists()) else { return false };
        for (up, folder) in self.base.ancestors().enumerate() {
            if folder == top || folder.parent().is_none() {
                return false;
            }
            // The folder is a name in the one above it: the files of that folder, and of those above it, have the say.
            if self.says_left_out(up + 1, folder, true) {
                return true;
            }
        }
        false
    }

    /// What the ignore files say of `path`, which is a folder when `is_dir`: only the files of the levels from the `from`-th on (0 is the base's own folder) are asked.
    fn says_left_out(&self, from: usize, path: &Path, is_dir: bool) -> bool {
        // What an `.ignore` file says is before what a `.gitignore` says, and that is before
        // `.git/info/exclude`; in each, the nearest folder that has a say has it.
        let kinds: [fn(&Level) -> &Gitignore; 3] = [|level| &level.ignore, |level| &level.git, |level| &level.exclude];
        let levels = self.levels.get(from..).unwrap_or_default();
        for kind in kinds {
            for level in levels {
                match kind(level).matched(path, is_dir) {
                    Match::Ignore(_) => return true,
                    Match::Whitelist(_) => return false,
                    Match::None => {}
                }
            }
        }
        false
    }
}

impl Level {
    fn at(folder: &Path) -> Level {
        // Not there is the usual: what is made of a file that cannot be read has nothing in it.
        let file = |name: &str| Gitignore::new(folder.join(name)).0;
        let mut exclude = GitignoreBuilder::new(folder);
        let _ = exclude.add(folder.join(".git").join("info").join("exclude"));
        Level { ignore: file(".ignore"), git: file(".gitignore"), exclude: exclude.build().unwrap_or_else(|_| Gitignore::empty()) }
    }
}

/// The repository or worktree a folder is in: the nearest folder up from it that has a `.git`
/// (a folder for a clone, a file for a worktree), or the folder itself. For the window's Files tree on this
/// computer, which also knows remembered non-git projects, see [`crate::projects::files_root_of`].
pub fn root_of(dir: &Path) -> PathBuf {
    let mut at = Some(dir);
    while let Some(here) = at {
        if here.join(".git").exists() {
            return here.to_path_buf();
        }
        at = here.parent();
    }
    dir.to_path_buf()
}

/// Reads the branch name (or 7-character commit prefix when detached) from a git directory's `HEAD`. A head that is on a commit because a rebase goes is the branch that the rebase will
/// put back (`rebase_state_of`), as `head_of` says it.
fn branch_from_gitdir(dir: &Path) -> Option<String> {
    let head = crate::os_fs::read_note(&dir.join("HEAD"))?;
    let head = head.trim();
    match head.strip_prefix("ref: refs/heads/") {
        Some(name) if !name.is_empty() => Some(name.to_string()),
        Some(_) => None,
        None if head.len() >= 7 && head.chars().all(|c| c.is_ascii_hexdigit()) => Some(rebase_state_of(dir).unwrap_or_else(|| head[..7].to_string())),
        None => None,
    }
}

/// Resolves the git directory for `root`: `.git` itself when it is a folder, or the `gitdir:` target when `.git` is a file.
fn gitdir_of(root: &Path) -> Option<PathBuf> {
    let git = root.join(".git");
    if git.is_file() {
        let text = crate::os_fs::read_note(&git)?;
        let line = text.lines().next()?.trim();
        let target = Path::new(line.strip_prefix("gitdir:")?.trim());
        if target.as_os_str().is_empty() {
            return None;
        }
        Some(if target.is_absolute() { target.to_path_buf() } else { root.join(target) })
    } else if git.is_dir() {
        Some(git)
    } else {
        None
    }
}

/// The branch a clone is on, from its `HEAD`; the first letters of the commit
/// when it is on none. A worktree has a file for its `.git` that says where
/// its own folder is.
pub fn branch_of(root: &Path) -> Option<String> {
    let dir = gitdir_of(root)?;
    branch_from_gitdir(&dir)
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct GitFound {
    pub root: PathBuf,
    pub branch: Option<String>,
    pub copy: Option<PathBuf>,
    pub made_by_cursio: bool,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum GitLookup {
    Found(GitFound),
    Broken,
    None,
}

#[cfg(any(test, test_support))]
thread_local! {
    /// How many times this thread asked the disk what git says of a folder (`git_project_of`, `copies_of`, `copy_entries_dir`, `entry_names`), for a test to count: what a window
    /// asks for each of its rows is counted where it reaches the disk (`session_copy_reads_tests`).
    static ASKED: std::cell::Cell<usize> = const { std::cell::Cell::new(0) };
}

/// How many asks this thread has made so far: a test counts the difference over what it does.
#[cfg(any(test, test_support))]
pub fn asks() -> usize {
    ASKED.with(std::cell::Cell::get)
}

#[cfg(any(test, test_support))]
fn asked() {
    ASKED.with(|asked| asked.set(asked.get() + 1));
}

/// What `read` says, and how many asks of the disk it made on this thread: a look that runs it on a thread of the disk's own (`stuck_disk`) hands the number back to the thread that waits (`count_here`).
#[cfg(any(test, test_support))]
pub fn counted<T>(read: impl FnOnce() -> T) -> (T, usize) {
    let before = asks();
    let said = read();
    (said, asks() - before)
}

/// `count` more asks for this thread: the ones that a thread of the disk's own made for it (`counted`).
#[cfg(any(test, test_support))]
pub fn count_here(count: usize) {
    ASKED.with(|asked| asked.set(asked.get() + count));
}

/// Resolves the git project and optional linked-worktree copy that `dir` is inside.
///
/// A linked worktree has a `.git` file pointing into `<common>/worktrees/<id>`; its `commondir` (or `../..` when
/// absent) names the common git directory of the main repository. When that common directory is `.git` or `.bare`,
/// the project root is its parent folder; when it is a standalone bare repository (`<name>.git`), the project root is
/// the bare repository folder itself. If the target or common directory is missing on disk (for instance, the main
/// folder was moved or deleted), `GitLookup::Broken` is returned so the caller reports "no project".
pub fn git_project_of(dir: &Path, home: Option<&Path>) -> GitLookup {
    #[cfg(any(test, test_support))]
    asked();
    let dir = crate::os_fs::canonical(dir).unwrap_or_else(|_| dir.to_path_buf());
    let home = home.map(|h| crate::os_fs::canonical(h).unwrap_or_else(|_| h.to_path_buf()));
    let mut at = Some(dir.as_path());
    while let Some(here) = at {
        if home.as_deref() == Some(here) || here.parent().is_none() {
            return GitLookup::None;
        }
        let dot_git = here.join(".git");
        match std::fs::symlink_metadata(&dot_git) {
            Ok(meta) if meta.is_dir() => {
                return GitLookup::Found(GitFound {
                    root: here.to_path_buf(),
                    branch: branch_from_gitdir(&dot_git),
                    copy: None,
                    made_by_cursio: false,
                });
            }
            Ok(meta) if meta.is_file() => {
                let Some(raw_admin) = gitdir_of(here) else {
                    return GitLookup::Broken;
                };
                let Ok(admin) = crate::os_fs::canonical(&raw_admin) else {
                    return GitLookup::Broken;
                };
                if !admin.is_dir() {
                    return GitLookup::Broken;
                }
                let commondir_file = admin.join("commondir");
                let has_commondir = commondir_file.is_file();
                let in_worktrees = admin.parent().and_then(|p| p.file_name()) == Some(std::ffi::OsStr::new("worktrees"));
                if has_commondir || in_worktrees {
                    let common = if has_commondir {
                        let Some(text) = crate::os_fs::read_note(&commondir_file) else {
                            return GitLookup::Broken;
                        };
                        let rel = text.trim();
                        if rel.is_empty() {
                            return GitLookup::Broken;
                        }
                        let raw_common = if Path::new(rel).is_absolute() {
                            PathBuf::from(rel)
                        } else {
                            admin.join(rel)
                        };
                        let Ok(common) = crate::os_fs::canonical(&raw_common) else {
                            return GitLookup::Broken;
                        };
                        common
                    } else {
                        let Some(common) = admin
                            .parent()
                            .and_then(|p| p.parent())
                            .and_then(|p| crate::os_fs::canonical(p).ok())
                        else {
                            return GitLookup::Broken;
                        };
                        common
                    };
                    if !common.is_dir() {
                        return GitLookup::Broken;
                    }
                    // When a real worktree has `commondir`, the main repository's `HEAD` must still be there; if the
                    // main working tree was gutted or its `.git` contents moved away, treat the copy as broken.
                    if has_commondir && !common.join("HEAD").is_file() {
                        return GitLookup::Broken;
                    }
                    let common_name = common.file_name().and_then(|n| n.to_str()).unwrap_or("");
                    let project_root = if common_name == ".git" || common_name == ".bare" {
                        let Some(parent) = common.parent() else {
                            return GitLookup::Broken;
                        };
                        if !parent.is_dir() || parent.parent().is_none() || home.as_deref() == Some(parent) {
                            return GitLookup::Broken;
                        }
                        parent.to_path_buf()
                    } else {
                        if common.parent().is_none() || home.as_deref() == Some(common.as_path()) {
                            return GitLookup::Broken;
                        }
                        common
                    };
                    let branch = branch_from_gitdir(&admin);
                    let made_by_cursio = admin.join(crate::worktree::MARKER).is_file()
                        || branch.as_deref().is_some_and(|b| b.starts_with(crate::worktree::BRANCH_PREFIX));
                    return GitLookup::Found(GitFound {
                        root: project_root,
                        branch,
                        copy: Some(here.to_path_buf()),
                        made_by_cursio,
                    });
                }
                // A submodule (`.git/modules/<name>`) has its own `HEAD` and is not under `worktrees/`: the nearest `.git` wins.
                if admin.join("HEAD").is_file() {
                    return GitLookup::Found(GitFound {
                        root: here.to_path_buf(),
                        branch: branch_from_gitdir(&admin),
                        copy: None,
                        made_by_cursio: false,
                    });
                }
                return GitLookup::Broken;
            }
            _ => {
                if here.join(".bare").is_dir() && here.join(".bare").join("HEAD").is_file() {
                    return GitLookup::Found(GitFound {
                        root: here.to_path_buf(),
                        branch: branch_from_gitdir(&here.join(".bare")),
                        copy: None,
                        made_by_cursio: false,
                    });
                }
                if here.join("worktrees").is_dir() && here.join("HEAD").is_file() {
                    return GitLookup::Found(GitFound {
                        root: here.to_path_buf(),
                        branch: branch_from_gitdir(here),
                        copy: None,
                        made_by_cursio: false,
                    });
                }
                at = here.parent();
            }
        }
    }
    GitLookup::None
}

/// Whether `dir` has a `.git` that makes it a main repository of its own (and not a linked worktree copy).
pub fn is_main_repo(dir: &Path) -> bool {
    let dot_git = dir.join(".git");
    if dot_git.is_dir() {
        return true;
    }
    if dot_git.is_file() {
        return matches!(git_project_of(dir, None), GitLookup::Found(found) if found.copy.is_none());
    }
    false
}

/// Lists the live linked-worktree copies of `project` by reading `<git-common-dir>/worktrees/*/gitdir` and `HEAD`
/// directly from the file system without spawning `git`. Prunable entries whose working tree folder no longer exists
/// on disk are skipped.
pub fn copies_of(project: &Path) -> Vec<crate::projects::Copy> {
    #[cfg(any(test, test_support))]
    asked();
    let project = crate::os_fs::canonical(project).unwrap_or_else(|_| project.to_path_buf());
    let Some(common) = common_dir_of(&project) else {
        return Vec::new();
    };
    let Ok(entries) = std::fs::read_dir(common.join("worktrees")) else {
        return Vec::new();
    };
    let mut copies = Vec::new();
    for entry in entries.flatten() {
        let admin = entry.path();
        if !admin.is_dir() {
            continue;
        }
        let Some(gitdir_text) = crate::os_fs::read_note(&admin.join("gitdir")) else {
            continue;
        };
        let gitdir_line = gitdir_text.trim();
        if gitdir_line.is_empty() {
            continue;
        }
        let raw_gitdir = if Path::new(gitdir_line).is_absolute() {
            PathBuf::from(gitdir_line)
        } else {
            admin.join(gitdir_line)
        };
        let raw_root = if raw_gitdir.file_name() == Some(std::ffi::OsStr::new(".git")) {
            let Some(parent) = raw_gitdir.parent() else { continue };
            parent.to_path_buf()
        } else {
            raw_gitdir
        };
        let Ok(root) = crate::os_fs::canonical(&raw_root) else {
            continue;
        };
        if !root.is_dir() || !root.join(".git").exists() {
            continue;
        }
        let branch = branch_from_gitdir(&admin);
        let made_by_cursio = admin.join(crate::worktree::MARKER).is_file()
            || branch.as_deref().is_some_and(|b| b.starts_with(crate::worktree::BRANCH_PREFIX));
        copies.push(crate::projects::Copy {
            project: project.clone(),
            root,
            branch,
            made_by_cursio,
        });
    }
    copies.sort_by(|a, b| a.root.cmp(&b.root));
    copies.dedup_by(|a, b| a.root == b.root);
    copies
}

/// Where git keeps what the copies of `project` share: the `.git` folder of a clone, the `.bare` folder of a project that is kept as a bare clone, or the folder itself when it
/// is a bare repository. None for a folder that is no main repository, which has no copies.
fn common_dir_of(project: &Path) -> Option<PathBuf> {
    if project.join(".git").is_dir() {
        Some(project.join(".git"))
    } else if project.join(".bare").is_dir() {
        Some(project.join(".bare"))
    } else if project.join("worktrees").is_dir() && project.join("HEAD").is_file() {
        Some(project.to_path_buf())
    } else {
        None
    }
}

/// The folder in which git keeps an entry for each copy of `project` (`<git folder>/worktrees`, where `copies_of` reads them): a copy that is made or taken away shows there first.
/// None for a folder that is no main repository.
pub fn copy_entries_dir(project: &Path) -> Option<PathBuf> {
    #[cfg(any(test, test_support))]
    asked();
    common_dir_of(project).map(|common| common.join("worktrees"))
}

/// The names of what is in `dir` (see `copy_entries_dir`), in order: none for a folder that is not there. A window asks this at every frame, so the disk is asked on a thread of its own and waited for
/// a blink (`stuck_disk`): None when it did not answer, and the one who asked keeps what it knew. A test counts the ask on the thread that makes it, not on the thread of the disk.
pub fn entry_names(dir: &Path) -> Option<Vec<std::ffi::OsString>> {
    #[cfg(any(test, test_support))]
    asked();
    let path = dir.to_path_buf();
    crate::stuck_disk::looked_in("entries", dir, move || {
        let mut names: Vec<std::ffi::OsString> =
            std::fs::read_dir(&path).map(|entries| entries.flatten().map(|entry| entry.file_name()).collect()).unwrap_or_default();
        names.sort();
        names
    })
}

/// The project a folder is in, and the branch it is on, when it is in one: the
/// nearest folder up from it that has a `.git`. The home folder is none,
/// though a `.git` may be in it, for the dotfiles: every folder that is in no
/// project of its own would be in that one. The root of the disk is none
/// either.
#[cfg(any(test, test_support))]
pub fn project_of(dir: &Path, home: Option<&Path>) -> Option<(PathBuf, Option<String>)> {
    match git_project_of(dir, home) {
        GitLookup::Found(found) => Some((found.root, found.branch)),
        GitLookup::Broken | GitLookup::None => None,
    }
}

/// The most files of a project that are looked through by name.
pub const INDEXED: usize = 100_000;

/// Whether a list that `index` made is as long as the list gets: the project may have more files than it names, so a count made from it is written with `diff::at_least` (`100,000+`), which is true of a project of
/// exactly that many too.
pub fn index_is_full(listed: usize) -> bool {
    listed >= INDEXED
}

/// Whether `root` holds more than a project does: the person's home, and every folder that holds the home (`/Users`, the root of the disk). A walk of it for the names of
/// its files reads all that the person keeps (the Mail, the Photos, the caches of every program) up to the cap, and on a Mac the folders of Documents, Desktop and Downloads
/// ask the person for leave in the name of a window that only wanted a list to offer.
pub fn too_wide_to_index(root: &Path, home: &Path) -> bool {
    home.starts_with(root)
}

/// What an `@` names at a root that is too wide to be walked (`too_wide_to_index`): the entries of ONE folder of it, as `(files, folders)`, each by its path from the root. `dir` is that folder's
/// path from the root as the person typed it: nothing for the root itself, else its folders each followed by a `/` (`Documents/Reports/`), so that one folder deeper is one more name and a `/`. One
/// read of one folder in the order of the Files panel (`list`: what the ignore files leave out is left out), and never a walk. None for a folder that cannot be read, that is no folder, or that is not
/// in the root (a `..`, a whole path or a doubled `/` in `dir` leaves it, or is no name that the person typed).
pub fn entries_one_level(root: &Path, dir: &str) -> Option<(Vec<String>, Vec<String>)> {
    if dir.contains("//") || !Path::new(dir).components().all(|part| matches!(part, std::path::Component::Normal(_))) {
        return None;
    }
    let listing = list(&root.join(dir));
    if listing.shut.is_some() {
        return None;
    }
    let (mut files, mut folders) = (Vec::new(), Vec::new());
    for entry in listing.entries {
        let named = format!("{dir}{}", entry.name);
        if entry.dir {
            folders.push(named);
        } else {
            files.push(named);
        }
    }
    Some((files, folders))
}

/// Every file of a project, by its path from the root, as `git` would list
/// them (what the ignore files leave out is not there), in the order of the
/// names.
pub fn index(root: &Path) -> Vec<String> {
    index_up_to(root, INDEXED)
}

/// Every file of a project up to `cap`, by its path from the root, as `git`
/// would list them (what the ignore files leave out is not there), in the
/// order of the names.
pub fn index_up_to(root: &Path, cap: usize) -> Vec<String> {
    index_within(root, cap, INDEX_TIME)
}

/// [`index_up_to`] that walks for no longer than `time`. A walk that is not done by then, or that has found `cap` files, ends with the files it has, and the project is noted as a large one (`with_large`): a person
/// whose project is a spool of files, or a disk that is slow, is told so and is not made to wait for the end of it.
fn index_within(root: &Path, cap: usize, time: Duration) -> Vec<String> {
    index_under(root, &crate::os_paths::home_dir(), cap, time)
}

/// `index_within` for a person whose home is `home`. A root that holds more than a project (`too_wide_to_index`: the home, and the folders that hold it) is not walked, and is noted as one that is not
/// searched whole, which the window says once: what a walk of it gives is the first of whatever the person and every program of the computer keep there, and not the files of a project.
fn index_under(root: &Path, home: &Path, cap: usize, time: Duration) -> Vec<String> {
    if too_wide_to_index(root, home) {
        note_large(root);
        return Vec::new();
    }
    walk_files(root, cap, &[], None, Some(time))
}

/// `index_up_to`, with the names of folders that are not gone into besides `NEVER`, no deeper than `depth` levels below the root when that is given, and for no longer than `time` when that is given (the
/// walks that an `@` asks for, `chat_offer::walk`, pass none: they end at their cap, so a big project is read to its end). A walk that ends at its cap or its clock notes the project as a large one (`with_large`).
pub fn walk_files(root: &Path, cap: usize, not_into: &'static [&'static str], depth: Option<usize>, time: Option<Duration>) -> Vec<String> {
    let (found, cut) = walk_until(root, cap, not_into, depth, time);
    if cut {
        note_large(root);
    }
    found
}

/// The first look at a project, which the whole walk follows (`chat_offer::walk::index_near`): it ends at its cap as any walk does, but it does not note the project as a large one. It is not
/// the list that stays: where the project is large, the walk that follows says so, and a project that this look could not hold whole is not told as partly listed while the whole is being read.
pub fn first_files(root: &Path, cap: usize, not_into: &'static [&'static str], depth: Option<usize>) -> Vec<String> {
    walk_until(root, cap, not_into, depth, None).0
}

/// The files of a walk, and whether it ended before the end of the project: at its `cap` or at the look of the clock that found `time` gone.
fn walk_until(root: &Path, cap: usize, not_into: &'static [&'static str], depth: Option<usize>, time: Option<Duration>) -> (Vec<String>, bool) {
    if cap == 0 {
        return (Vec::new(), false);
    }
    let began = Instant::now();
    let walk = ignore::WalkBuilder::new(root)
        .hidden(false)
        .git_ignore(true)
        .git_exclude(true)
        .git_global(false)
        .parents(true)
        .require_git(false)
        .follow_links(false)
        .max_depth(depth)
        // Not gone into, and not just not listed: a `.git` has thousands of files.
        .filter_entry(move |entry| {
            let name = entry.file_name().to_string_lossy();
            !NEVER.contains(&&*name) && !not_into.contains(&&*name)
        })
        .build();
    let mut found = Vec::new();
    let mut cut = false;
    for (looked, entry) in walk.flatten().enumerate() {
        if looked % CLOCK_EVERY == 0 && time.is_some_and(|time| began.elapsed() >= time) {
            cut = true;
            break;
        }
        if !entry.file_type().is_some_and(|kind| kind.is_file()) {
            continue;
        }
        if let Ok(path) = entry.path().strip_prefix(root) {
            found.push(crate::os_fs::git_name(path));
            if found.len() >= cap {
                cut = true;
                break;
            }
        }
    }
    found.sort_unstable();
    (found, cut)
}

// ---- what has changed -----------------------------------------------------------

/// How a file stands with git, as the letter that a person knows it by.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Mark {
    Modified,
    Added,
    Deleted,
    Renamed,
    /// Not known to git yet.
    Untracked,
    /// Both sides changed it, and it is not settled.
    Conflict,
}

impl Mark {
    pub fn letter(self) -> &'static str {
        match self {
            Mark::Modified => "M",
            Mark::Added => "A",
            Mark::Deleted => "D",
            Mark::Renamed => "R",
            Mark::Untracked => "U",
            Mark::Conflict => "!",
        }
    }

    /// What it says of the file, for a tooltip.
    pub fn title(self) -> &'static str {
        match self {
            Mark::Modified => "Changed since the last commit",
            Mark::Added => "Added to the next commit",
            Mark::Deleted => "Deleted",
            Mark::Renamed => "Renamed",
            Mark::Untracked => "New, not in git yet",
            Mark::Conflict => "In conflict: both sides changed it",
        }
    }
}

/// A file that is not as it was committed, by its path from the root of the
/// project. A folder that is all new is one change, and its path ends with `/`
/// as git says it.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Change {
    pub path: String,
    pub mark: Mark,
    /// Where a renamed file was, by its path from the root of the project: git says it after the new path. None for every other change, and
    /// for a Cursio on another computer that is older than this field (it is left out of what is sent when it is none).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub from: Option<String>,
}

/// The most changes that are kept of a project: more than this is not a list
/// to look at.
const MOST_CHANGES: usize = 3000;

/// What `git status --porcelain=v1 -z` said, as changes in the order of the
/// paths. A line is the two letters of how the index and the files stand, a
/// space, and the path; a rename says where it was from after that.
pub fn parse_status(said: &[u8]) -> Vec<Change> {
    let mut changes = Vec::new();
    let mut parts = said.split(|byte| *byte == 0);
    while let Some(entry) = parts.next() {
        if entry.len() < 4 || entry[2] != b' ' {
            continue;
        }
        let (x, y) = (entry[0] as char, entry[1] as char);
        let path = String::from_utf8_lossy(&entry[3..]).into_owned();
        // Where it was from is the next of the parts, and is not a change of its own: a rename keeps it (`Change::from`), a copy has no use for it.
        let mut from = None;
        if matches!(x, 'R' | 'C') || matches!(y, 'R' | 'C') {
            from = parts.next().filter(|old| !old.is_empty()).map(|old| String::from_utf8_lossy(old).into_owned());
        }
        let mark = match (x, y) {
            ('!', '!') => continue,
            ('?', '?') => Mark::Untracked,
            ('U', _) | (_, 'U') | ('A', 'A') | ('D', 'D') => Mark::Conflict,
            ('R', _) | (_, 'R') => Mark::Renamed,
            ('D', _) | (_, 'D') => Mark::Deleted,
            ('A', _) | ('C', _) | (_, 'A') => Mark::Added,
            _ => Mark::Modified,
        };
        changes.push(Change { path, mark, from: from.filter(|_| mark == Mark::Renamed) });
    }
    changes.sort_by(|a, b| a.path.cmp(&b.path));
    changes.truncate(MOST_CHANGES);
    changes
}

/// Whether a list of `kept` changes from `parse_status` may have been cut: it holds the most that are kept, and the list does not say how
/// many git said past its end, so one that long is taken to be cut. A count made from it is written with `diff::at_least`, which says
/// "at least" and is true of a list of exactly that many too (b52).
pub fn is_cut(kept: usize) -> bool {
    kept >= MOST_CHANGES
}

/// What has changed in a project, as the tree of its files asks of it: how a
/// file stands, and how much of a folder has changed. Every path that is kept for a question, and every one that asks, is in the one form of
/// the letters (`fold::form`): git on a Mac says `й` as one character, and the tree has the name as its disk gave it, which for a file out of
/// a zip or an older disk is `и` and a mark, so that without it that file would never be marked.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Changes {
    list: Vec<Change>,
    files: HashMap<String, Mark>,
    /// The folders that are all new, as git says them (with the `/`).
    whole: Vec<String>,
    /// How many changes are in each folder (not counting itself), by its path.
    folders: HashMap<String, usize>,
}

impl Changes {
    pub fn new(list: Vec<Change>) -> Changes {
        let mut changes = Changes { list, ..Changes::default() };
        for change in &changes.list {
            let path = crate::fold::form(&change.path);
            let plain = path.trim_end_matches('/');
            if path.ends_with('/') {
                changes.whole.push(path.to_string());
            } else {
                changes.files.insert(plain.to_string(), change.mark);
            }
            // Each folder the change is in has one more.
            let mut at = plain;
            while let Some((folder, _)) = at.rsplit_once('/') {
                *changes.folders.entry(folder.to_string()).or_default() += 1;
                at = folder;
            }
        }
        changes
    }

    pub fn list(&self) -> &[Change] {
        &self.list
    }

    pub fn len(&self) -> usize {
        self.list.len()
    }

    pub fn is_empty(&self) -> bool {
        self.list.is_empty()
    }

    /// How a file stands, by its path from the root: for a file that is in a
    /// folder that is all new, new; for a folder, only when it is all new.
    pub fn mark_of(&self, path: &str) -> Option<Mark> {
        let path = crate::fold::form(path);
        let path: &str = &path;
        if let Some(mark) = self.files.get(path) {
            return Some(*mark);
        }
        self.whole
            .iter()
            .any(|folder| {
                let folder = folder.as_str();
                path.starts_with(folder) || folder.strip_suffix('/') == Some(path)
            })
            .then_some(Mark::Untracked)
    }

    /// How many changes are in a folder, by its path from the root.
    pub fn under(&self, folder: &str) -> usize {
        self.folders.get(&*crate::fold::form(folder)).copied().unwrap_or(0)
    }
}

/// How long git has to say what has changed.
const PATIENCE: Duration = Duration::from_secs(8);

/// The git to ask: one on the path. On a Mac `/usr/bin/git` is a stand-in that
/// offers to install the developer tools when they are not there, and it is
/// not run then.
pub fn git() -> Option<PathBuf> {
    let home = crate::os_paths::home_var().and_then(|home| home.into_string().ok()).unwrap_or_default();
    // On Windows, Git for Windows set up for "Git Bash only" is off the PATH: it is found in the folders of its setup (`win_git`).
    git_in(&std::env::var("PATH").unwrap_or_default(), &home).or_else(crate::win_git::standard_git)
}

/// `git` for a PATH and a home that are given, so that a test does not depend on the environment of its process. Only a folder named
/// from the root is searched (`agents::path_dirs`): a `.` or an empty entry is the folder of whatever project the process is in, and a
/// file called `git` at the top of a cloned repository would be the one that ran.
fn git_in(path: &str, home: &str) -> Option<PathBuf> {
    let mut dirs: Vec<String> = crate::agents::path_dirs(std::ffi::OsStr::new(path)).iter().map(|dir| dir.to_string_lossy().into_owned()).collect();
    for extra in ["/opt/homebrew/bin", "/usr/local/bin", "/usr/bin", "/bin"] {
        if !dirs.iter().any(|dir| dir == extra) {
            dirs.push(extra.to_string());
        }
    }
    dirs.push(crate::os_paths::join_text(home, ".nix-profile/bin"));
    // A program has the file name that the system runs: `git` on a Unix, `git.exe` and the other endings of PATHEXT on Windows.
    let files = crate::os_exec::program_names("git");
    dirs.into_iter().flat_map(|dir| files.iter().map(move |file| Path::new(&dir).join(file))).filter(|path| path.is_absolute()).find(|path| {
        path.is_file()
            && (!cfg!(target_os = "macos")
                || path != Path::new("/usr/bin/git")
                || Path::new("/Library/Developer/CommandLineTools/usr/bin/git").is_file()
                || Path::new("/Applications/Xcode.app/Contents/Developer/usr/bin/git").is_file())
    })
}

/// What it says when `git` finds no git: one sentence for the one fact, whoever tells it (`gitops::Error::NoGit`, which an agent reads
/// in the JSON of the tools, `checkpoint::Error::NoGit` and what asks git here, whose words are shown in the diff pane).
pub const GIT_NOT_INSTALLED: &str = "git is not installed";

/// The most that is taken of what git says at once; what is more is read and let go.
const GIT_MOST: u64 = 4 * 1024 * 1024;

/// Asks git something in a project, so that it takes no lock (a commit that an
/// agent makes at the same time is not made to fail by it), starts no daemon,
/// and does not wait for a password. A path that is given is the path: a file
/// called `*.rs` or `:(top)a` is that file, not a pattern that names others.
/// What it wrote, when it said it in time.
pub fn ask_git(root: &Path, args: &[&str]) -> Result<Vec<u8>, String> {
    let program = git().ok_or(GIT_NOT_INSTALLED)?;
    let mut command = crate::os_exec::command(program);
    command
        // `core.longpaths`: a person who never set it has git for Windows leave a folder whose path is longer than 259 letters unopened and say nothing, and the files in it are new files that nobody lists.
        .args(["--no-optional-locks", "-c", "core.fsmonitor=false", "-c", "core.quotepath=off", "-c", "core.longpaths=true"])
        .args(args)
        .current_dir(root)
        .env("GIT_OPTIONAL_LOCKS", "0")
        .env("GIT_LITERAL_PATHSPECS", "1")
        .env("GIT_TERMINAL_PROMPT", "0")
        .env("LC_ALL", "C");
    // A shell that keeps the repository of its dotfiles in `GIT_DIR`, or a hook that started this program, would have the changes of another project shown for this one.
    crate::gitops::forget_repository(&mut command);
    read_within(&mut command, PATIENCE).map(|(said, _)| said)
}

/// Runs `command` and gives what it wrote to standard output (the first `GIT_MOST` bytes of it), when it ended well within `patience`; and whether it said more than that,
/// which ends it at that moment: the rest is for no one, and a diff of hundreds of megabytes is not waited for to its end (the card that shows the first part of a change
/// says that it is a part). One that is not done by then is
/// ended, with what it started, and is not waited for: on Windows the program that `git` names is a launcher that starts the git and waits for it (`cmd\git.exe` of
/// Git for Windows, the shim of a package manager), so that ending the launcher ends no more than the launcher, and the git goes on with the pipe that its words come
/// through, which a read to the pipe's end waits for until git is done (a git that was given eight seconds held the call up for as long as it took, and for good on a share
/// that did not answer).
fn read_within(command: &mut std::process::Command, patience: Duration) -> Result<(Vec<u8>, bool), String> {
    command.stdin(Stdio::null()).stdout(Stdio::piped()).stderr(Stdio::null());
    let mut child = command.spawn().map_err(|problem| crate::io_words::why_not_started(&problem))?;
    let mut out = child.stdout.take().ok_or("no output")?;
    let (said, heard) = std::sync::mpsc::channel::<(Vec<u8>, bool)>();
    std::thread::spawn(move || {
        let mut bytes = Vec::new();
        let _ = (&mut out).take(GIT_MOST).read_to_end(&mut bytes);
        // One byte more, or the end of the pipe: that tells whether it said more than is kept. Said now, so that a call that is waiting on it ends git and does not wait for the rest.
        let mut next = [0u8; 1];
        let more = loop {
            match out.read(&mut next) {
                Ok(count) => break count > 0,
                Err(error) if error.kind() == std::io::ErrorKind::Interrupted => {}
                Err(_) => break false,
            }
        };
        let _ = said.send((bytes, more));
        // What is more (for a call that was not ended: it came to its end by itself) is read and let go, so that git is not left waiting to say it.
        let _ = std::io::copy(&mut out, &mut std::io::sink());
    });
    let deadline = Instant::now() + patience;
    let mut first = None;
    let finished = loop {
        first = first.or_else(|| heard.try_recv().ok());
        if first.as_ref().is_some_and(|(_, more)| *more) {
            break true;
        }
        match child.try_wait() {
            Ok(Some(status)) => break status.success(),
            Ok(None) if Instant::now() < deadline => std::thread::sleep(Duration::from_millis(5)),
            _ => break false,
        }
    };
    let ended = child.try_wait().ok().flatten().is_some();
    if !ended {
        // What the program started is ended first, found by the parent that the system lists for each program (a Unix program is git itself, and the kill is all there is).
        #[cfg(windows)]
        let _ = crate::os_process::kill_hard_group(child.id() as crate::os_process::Pid);
        let _ = child.kill();
        let _ = child.wait();
    }
    if !finished {
        // The reader is let go: it ends by itself when the last program that holds the pipe lets it go.
        return Err("git did not say".to_string());
    }
    match first {
        Some(said) => Ok(said),
        // Git is done; the pipe is read to its end, which is only waited for if a program that git started holds it.
        None => heard.recv().map_err(|_| "git did not say".to_string()),
    }
}

/// What git is asked of the files that it does not know: of a project, all that are new and not ignored; of a folder that holds more than a project (`too_wide_to_index`: the person's home, where a clone of the
/// dotfiles may be rooted) none, so that what is looked at is what git tracks, and a look at the home is not a walk of everything that the person keeps in it. `gitops::status` asks the same way.
pub fn untracked_asked(root: &Path, home: &Path) -> &'static str {
    if too_wide_to_index(root, home) { "--untracked-files=no" } else { "--untracked-files=normal" }
}

/// What has changed in a project: what `git status` says. A folder that is no
/// clone has none. Where git is not, or is too slow, the problem.
pub fn status(root: &Path) -> Result<Vec<Change>, String> {
    status_under(root, &crate::os_paths::home_dir())
}

/// `status` for a person whose home is `home`.
fn status_under(root: &Path, home: &Path) -> Result<Vec<Change>, String> {
    if !root.join(".git").exists() {
        return Ok(Vec::new());
    }
    ask_git(root, &["status", "--porcelain=v1", "-z", untracked_asked(root, home)]).map(|bytes| parse_status(&bytes))
}

/// Of `names`, each the path of a file of a project from `root` (as git spells it, a `/` between the folders), those that are not on the disk now, in the order they were given. Each is looked for as it is
/// (`symlink_metadata`: a link is what it is, and not what it leads to), and is gone only when the disk says that nothing is there, or that a file is where a folder of its path should be. What is there, what cannot be looked
/// at (a folder that is not let be searched, a disk that fails) and what is not a name down from the root (a `..`, a path that begins at the root of a disk, a control in a name, a U+FFFD that stands for bytes of a name that were
/// no text, which no file is looked for by) is not said to be gone. Nor is a name whose way down goes through a link, which may lead out of the project, and nor is any of them when `root` is no folder now: a disk that is not
/// there says nothing of what was on it. Nothing that git says is asked, so a file that git does not know (a new one, the old name of a rename) is looked for like any other, and one that git calls deleted because it was only
/// taken out of the index is on the disk and is not told.
pub fn gone_under(root: &Path, names: &[String]) -> Vec<String> {
    if !root.is_dir() {
        return Vec::new();
    }
    names.iter().filter(|name| is_gone(root, name)).cloned().collect()
}

/// Whether the file `name`, down from `root`, is not on the disk (`gone_under`).
fn is_gone(root: &Path, name: &str) -> bool {
    use std::io::ErrorKind::{NotADirectory, NotFound};
    // The parts are cut at a `/` and each is a plain name: a name that ends in one makes a file look like a folder to the disk, and where a `\` or a `:` is more than a letter (Windows) it is no name.
    // A U+FFFD is what a listing puts for bytes of a name that were no text: the file by that name is not at the name that was made of it, so nothing is known of it.
    let plain = |part: &str| !part.is_empty() && part != "." && part != ".." && !part.chars().any(|letter| letter.is_control() || letter == '\u{fffd}') && crate::far_path::Style::HERE.keeps(part);
    if !name.split('/').all(plain) {
        return false;
    }
    let nothing_there = |error: &std::io::Error| matches!(error.kind(), NotFound | NotADirectory);
    match root.join(name).symlink_metadata() {
        Ok(_) => return false,
        Err(error) if !nothing_there(&error) => return false,
        Err(_) => {}
    }
    // Nothing is at the end of it. That says so of the project only when the folders on the way are the project's own, so each of them, from the root down, is looked at itself.
    let mut at = root.to_path_buf();
    let mut parts = name.split('/').peekable();
    while let Some(part) = parts.next() {
        if parts.peek().is_none() {
            break;
        }
        at.push(part);
        match at.symlink_metadata() {
            Ok(found) if found.is_dir() => {}
            Ok(found) if found.file_type().is_symlink() => return false,
            Ok(_) => return true,
            Err(error) => return nothing_there(&error),
        }
    }
    true
}

/// Before the first commit the index and work tree are changes from an empty tree. Keep the usual single call for an existing HEAD.
/// Only retry when Git explicitly reports an initial branch. Hash the empty input without writing an object, using this repository's format.
fn from_head(root: &Path, diff: impl Fn(&str) -> Result<Vec<u8>, String>) -> Result<Vec<u8>, String> {
    let error = match diff("HEAD") {
        Ok(bytes) => return Ok(bytes),
        Err(error) => error,
    };
    if error != "git did not say" {
        return Err(error);
    }
    let status = ask_git(root, &["status", "--porcelain=v2", "--branch", "--untracked-files=no", "--ignore-submodules=all"])?;
    if !status.starts_with(b"# branch.oid (initial)\n") {
        return Err(error);
    }
    let tree = ask_git(root, &["hash-object", "-t", "tree", "--stdin"])?;
    let tree = String::from_utf8_lossy(&tree);
    let id = tree.trim();
    if !matches!(id.len(), 40 | 64) || !id.bytes().all(|b| b.is_ascii_hexdigit()) {
        return Err(error);
    }
    diff(id)
}

/// How many lines were put in and taken out of each file that git knows, since
/// the last commit, by its path from the root. A file that is new to git has no
/// count here (it is not a change to anything).
pub fn numstat(root: &Path) -> Result<HashMap<String, crate::diff::Count>, String> {
    if !root.join(".git").exists() {
        return Ok(HashMap::new());
    }
    // The `--` ends the revisions: a file or a folder called `HEAD` at the top of the project makes a bare `HEAD` a name that is a revision and a path, which git refuses.
    from_head(root, |base| ask_git(root, &["diff", "--numstat", "-z", "--no-renames", "--no-ext-diff", "--no-textconv", base, "--"]))
        .map(|bytes| crate::diff::parse_numstat(&bytes))
}

/// A path that is inside the project, as it is told to git: from the root, and
/// not out of it.
fn inside(path: &str) -> bool {
    use std::path::Component;
    let path = Path::new(path);
    !path.as_os_str().is_empty()
        && path.components().all(|part| matches!(part, Component::Normal(_) | Component::CurDir))
}

/// What changed in a file since the last commit, as git writes it.
pub fn diff_of(root: &Path, path: &str) -> Result<String, String> {
    if !inside(path) {
        return Err("That is not a file of the project.".to_string());
    }
    let said = from_head(root, |base| {
        ask_git(root, &["diff", base, "--no-color", "--no-ext-diff", "--no-textconv", "--no-renames", "--unified=3", "--", path])
    })?;
    Ok(String::from_utf8_lossy(&said).into_owned())
}

/// How many bytes of a file that is new are read to show it.
pub const NEW_FILE: u64 = 400 * 1024;
/// How many files that are new have their lines counted, how long a file may be for that, and how much of all of them is read for one count. A file past these has no number: the lines of its first part
/// are no count of it, and a row that said `+2,000` of a file of nine thousand lines said what is not so.
const MOST_NEW_COUNTED: usize = 200;
const NEW_COUNTED: u64 = 8 * 1024 * 1024;
const NEW_COUNTED_ALL: u64 = 32 * 1024 * 1024;

/// What looking at a change shows, as it was read: what git says of a file it
/// knows, a file that is new as it is, or why there is nothing to show. It is
/// what a window asks of the computer a project is on (see `far`), and reads
/// from its own disk the same way.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "how", rename_all = "snake_case")]
pub enum Seen {
    /// What `git diff` writes of a file that git knows.
    Diff { text: String },
    /// A file that git does not know yet.
    New { text: String },
    /// There is nothing to show, and why.
    Said { text: String },
}

/// Reads what changed in a file: what git says of it, and for a file that git
/// does not know yet, the file itself.
pub fn seen(root: &Path, path: &str, mark: Mark) -> Seen {
    if mark == Mark::Untracked {
        return match new_file(root, path, NEW_FILE) {
            Some((text, _)) => Seen::New { text },
            None => Seen::Said { text: "It is not text, or it cannot be read: there is nothing to show.".to_string() },
        };
    }
    match diff_of(root, path) {
        Ok(text) => Seen::Diff { text },
        Err(why) => Seen::Said { text: why },
    }
}

/// How many lines the changes put in and took out: what git counts for the
/// files it knows, and the lines of the files it does not know yet.
pub fn counts(root: &Path, changes: &[Change]) -> HashMap<String, crate::diff::Count> {
    counts_within(root, changes, NEW_COUNTED_ALL)
}

/// `counts`, with at most `all` bytes read of the files that are new, all of them together: a file that is longer than what is left of that has no number, and costs none of it.
fn counts_within(root: &Path, changes: &[Change], all: u64) -> HashMap<String, crate::diff::Count> {
    let mut counts = numstat(root).unwrap_or_default();
    let new = changes.iter().filter(|change| change.mark == Mark::Untracked && !change.path.ends_with('/'));
    let mut left = all;
    for change in new.take(MOST_NEW_COUNTED) {
        if let Some((lines, read)) = new_file_lines(root, &change.path, NEW_COUNTED.min(left)) {
            left = left.saturating_sub(read);
            counts.insert(change.path.clone(), crate::diff::Count { added: lines, removed: 0, binary: false });
        }
    }
    counts
}

/// Opens a file to read it without waiting: a named pipe that nobody writes to makes `open(2)` wait for ever, and with it the
/// background task that asked. `O_NONBLOCK` brings the open back at once (a regular file takes no notice of it); the caller
/// looks at what it got (`is_file`), so a pipe, also behind a symlink, is not read.
fn open_nowait(path: &Path) -> std::io::Result<std::fs::File> {
    use crate::os_fs::OpenOptionsExt;
    std::fs::OpenOptions::new().read(true).custom_flags(crate::os_fs::O_NONBLOCK).open(path)
}

/// A file that git does not know yet, as text: the first `most` bytes of it, and
/// how many lines they have. Nothing for a file that is not text, or is not
/// one.
pub fn new_file(root: &Path, path: &str, most: u64) -> Option<(String, usize)> {
    if !inside(path) {
        return None;
    }
    let file = open_nowait(&root.join(path)).ok()?;
    if !file.metadata().ok()?.is_file() {
        return None;
    }
    let mut bytes = Vec::new();
    file.take(most).read_to_end(&mut bytes).ok()?;
    // A zero byte in the first part is what makes a file not text.
    if bytes.iter().take(8000).any(|byte| *byte == 0) {
        return None;
    }
    let text = String::from_utf8_lossy(&bytes).into_owned();
    let lines = text.lines().count();
    Some((text, lines))
}

/// The lines of a file that git does not know yet, counted over the whole of it as it is read (no text is kept), and how many bytes were read for it: the same count that `new_file` gives for a file that it reads
/// whole. None for a file that is not text (a zero byte among its first 8000), cannot be read, or is longer than `most` bytes, which is known from its size before it is read and from what was read after (a file that
/// grows under the reading is left out as well): the lines of the first part of a longer file are no count of it.
fn new_file_lines(root: &Path, path: &str, most: u64) -> Option<(usize, u64)> {
    if !inside(path) {
        return None;
    }
    let mut file = open_nowait(&root.join(path)).ok()?;
    let meta = file.metadata().ok()?;
    if !meta.is_file() || meta.len() > most {
        return None;
    }
    let (mut lines, mut read, mut last) = (0usize, 0u64, b'\n');
    let mut chunk = vec![0u8; 64 * 1024];
    loop {
        let count = match file.read(&mut chunk) {
            Ok(0) => break,
            Ok(count) => count,
            Err(error) if error.kind() == std::io::ErrorKind::Interrupted => continue,
            Err(_) => return None,
        };
        if read < 8000 && chunk[..count].iter().take((8000 - read) as usize).any(|byte| *byte == 0) {
            return None;
        }
        read += count as u64;
        if read > most {
            return None;
        }
        lines += chunk[..count].iter().filter(|byte| **byte == b'\n').count();
        last = chunk[count - 1];
    }
    // The last line has no end of line of its own when the file does not end with one; a file with no bytes has no line.
    Some((lines + usize::from(last != b'\n'), read))
}

// ---- what a tab says of its folder (see `facts`) -----------------------------------------------------------------

/// The git folder of a project: its `.git`, or the folder that the `.git` file of a linked worktree names.
pub fn git_folder(root: &Path) -> Option<PathBuf> {
    let dot = root.join(".git");
    if dot.is_dir() {
        return Some(dot);
    }
    crate::facts::gitdir_of(&crate::os_fs::read_note(&dot)?, root)
}

/// What the `HEAD` file of a git folder says, as it says it.
fn written_head_of(git: &Path) -> crate::facts::Head {
    crate::os_fs::read_note(&git.join("HEAD")).map_or(crate::facts::Head::Unknown, |text| crate::facts::parse_head(&text))
}

/// The branch that a rebase going on in a git folder will put back, from the folders that git keeps its state in while it goes (`facts::rebase_branch_of`): none where no rebase
/// goes, and where the rebase was begun on a commit and not on a branch. A linked worktree keeps its own, in its own git folder.
fn rebase_state_of(git: &Path) -> Option<String> {
    ["rebase-merge", "rebase-apply"].iter().find_map(|state| crate::facts::rebase_branch_of(&crate::os_fs::read_note(&git.join(state).join("head-name"))?))
}

/// The branch that a rebase going on in a git folder will put back, while it goes: git has `HEAD` on a commit then, and that (and a state folder that names a branch) is how a
/// rebase shows. None for a folder whose `HEAD` is on a branch, whatever a state folder left behind says.
pub fn rebasing_branch(git: &Path) -> Option<String> {
    matches!(written_head_of(git), crate::facts::Head::Detached(_)).then(|| rebase_state_of(git)).flatten()
}

/// What the `HEAD` of a git folder says. While a rebase goes git has `HEAD` on a commit, and the branch that the person is on is the one the rebase will put back: it is that
/// branch that is said, so that what is kept by the name of a branch (its pull request, its row on the Board) is not lost for as long as a rebase waits on a conflict.
pub fn head_of(git: &Path) -> crate::facts::Head {
    match written_head_of(git) {
        crate::facts::Head::Detached(short) => rebase_state_of(git).map_or(crate::facts::Head::Detached(short), crate::facts::Head::Branch),
        head => head,
    }
}

/// The branch that the remote called `remote` calls its own (`refs/remotes/REMOTE/HEAD`), when a clone has taken note of it. A
/// linked worktree keeps the refs in the git folder it was made from, which its own names in `commondir`. A name that is a way out of
/// the folder of the refs (a config can say any) is no remote's.
pub fn remote_default(git: &Path, remote: &str) -> Option<String> {
    if remote.split(['/', '\\']).any(|part| matches!(part, "" | "." | "..")) {
        return None;
    }
    let common = crate::os_fs::read_note(&git.join("commondir")).map_or_else(|| git.to_path_buf(), |relative| git.join(relative.trim()));
    crate::facts::default_branch_of(&crate::os_fs::read_note(&common.join("refs").join("remotes").join(remote).join("HEAD"))?, remote)
}

/// The branch that the project's own remote calls its own: the remote is the one that every other read of a project has for it (`gitops::primary_remote`:
/// the only one the project has, whatever it is called, else `origin`; `origin` where there is none), and the branch is what a clone noted of it (`remote_default`).
/// `root` is the folder of the project and `git` its git folder.
pub fn project_default(root: &Path, git: &Path) -> Option<String> {
    let remote = crate::gitops::primary_remote(root).unwrap_or_else(|| "origin".to_string());
    remote_default(git, &remote)
}

/// What `git status --porcelain=v2 --branch` says of a project: how many files differ and how far its branch is from the
/// one it follows. Nothing when git is not here, or too slow (it is asked as every other question is: with no lock taken).
pub fn branch_status(root: &Path) -> Option<crate::facts::Status> {
    let said = ask_git(root, &["status", "--porcelain=v2", "--branch", untracked_asked(root, &crate::os_paths::home_dir())]).ok()?;
    Some(crate::facts::parse_status_v2(&said))
}

/// The most of a file that is read to show it: the first 2 MB, and of those the first 20,000 lines.
pub const GLANCE_BYTES: u64 = 2 << 20;
pub const GLANCE_LINES: usize = 20_000;

/// What a file looks like to someone who is going to read it: how big it is, and, when it is text, the first part of it. It is
/// what the window shows of a file that was clicked in the files, and what a far end says of one.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Glance {
    pub size: u64,
    /// The text, up to the most that is shown (whole lines): none for a file that is not text.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub text: Option<String>,
    /// How many lines `text` has.
    #[serde(default)]
    pub lines: usize,
    /// There is more of the file than `text` has.
    #[serde(default)]
    pub cut: bool,
}

/// Reads the first part of a file of a project, by its path from the root: at most `most_bytes` of it, and of those at most
/// `most_lines` lines, ending at the end of a line when the file goes on. A zero byte in the first part is what makes a file not
/// text (it has none of it here), unless the file begins with the byte order mark of UTF-16 (`glance_of_bytes`). A path that is not down
/// from the root is not read.
pub fn glance(root: &Path, path: &str, most_bytes: u64, most_lines: usize) -> Result<Glance, String> {
    if !inside(path) {
        return Err("That is not a file of the project.".to_string());
    }
    let file = open_nowait(&root.join(path)).map_err(|why| format!("It cannot be read: {}.", crate::io_words::why(&why)))?;
    let meta = file.metadata().map_err(|why| format!("It cannot be read: {}.", crate::io_words::why(&why)))?;
    if !meta.is_file() {
        return Err("It is not a file.".to_string());
    }
    let size = meta.len();
    let mut bytes = Vec::new();
    file.take(most_bytes).read_to_end(&mut bytes).map_err(|why| format!("It cannot be read: {}.", crate::io_words::why(&why)))?;
    Ok(glance_of_bytes(size, &bytes, most_lines))
}

/// What `glance` makes of the first bytes of a file that is `size` bytes long: the same for bytes that did not come from the disk (a file as a
/// revision of the project has it, `gitops::show`). `bytes` are what was read, which is the whole file when it is not longer than them.
/// A file that begins with the byte order mark of UTF-16 is text whatever zeros it has (Windows PowerShell 5.1 writes one with `>`), and is read as
/// the text search reads it (`project::utf16_of`), so that the line the search counts in it is the line that is shown.
pub fn glance_of_bytes(size: u64, bytes: &[u8], most_lines: usize) -> Glance {
    let utf16 = crate::project::utf16_of(bytes);
    if utf16.is_none() && bytes.iter().take(8000).any(|byte| *byte == 0) {
        return Glance { size, text: None, lines: 0, cut: false };
    }
    let mut cut = size > bytes.len() as u64;
    let mut text = utf16.unwrap_or_else(|| String::from_utf8_lossy(bytes).into_owned());
    // A file that goes on is shown to the end of a line, not in the middle of one.
    if cut && let Some(at) = text.rfind('\n') {
        text.truncate(at + 1);
    }
    let mut seen = 0;
    let mut end = None;
    for (at, _) in text.match_indices('\n') {
        seen += 1;
        if seen == most_lines && at + 1 < text.len() {
            end = Some(at + 1);
            break;
        }
    }
    if let Some(end) = end {
        text.truncate(end);
        cut = true;
    }
    // A line of a minified bundle is one row of text for the window to shape: it is cut where it is read (the file is cut too).
    let text = crate::diff::cut_lines(text);
    let lines = text.matches('\n').count() + usize::from(!text.is_empty() && !text.ends_with('\n'));
    Glance { size, text: Some(text), lines, cut }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;

    fn folder(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("cursio-disk-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        crate::os_fs::canonical(&dir).unwrap_or(dir)
    }

    fn names(listing: &Listing) -> Vec<String> {
        listing.entries.iter().map(|entry| format!("{}{}", entry.name, if entry.dir { "/" } else { "" })).collect()
    }

    #[test]
    fn folders_come_first_then_files_each_by_name_and_what_git_leaves_out_is_not_there() {
        let dir = folder("order");
        fs::create_dir_all(dir.join("src")).unwrap();
        fs::create_dir_all(dir.join("target/debug")).unwrap();
        fs::create_dir_all(dir.join(".git")).unwrap();
        fs::write(dir.join(".gitignore"), "target\n*.log\n").unwrap();
        fs::write(dir.join("README.md"), "").unwrap();
        fs::write(dir.join("Cargo.toml"), "").unwrap();
        fs::write(dir.join("build.log"), "").unwrap();
        fs::write(dir.join(".DS_Store"), "").unwrap();
        fs::write(dir.join("src/main.rs"), "").unwrap();
        let listing = list(&dir);
        assert_eq!(names(&listing), ["src/", ".gitignore", "Cargo.toml", "README.md"]);
        assert_eq!(listing.more, 0);
        assert_eq!(listing.entries[0].path, dir.join("src"));
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn names_with_yo_stand_beside_the_same_names_with_ye_as_a_dictionary_has_them() {
        // His A1152g: a Russian dictionary has `ёж` right after `еж`, and not after `я`. Folders: еж, ёж, ели, ёлки; files: арбуз, еж, ёж, Яблоко.
        let dir = folder("yo");
        for name in ["\u{451}\u{43b}\u{43a}\u{438}", "\u{435}\u{43b}\u{438}", "\u{451}\u{436}", "\u{435}\u{436}"] {
            fs::create_dir_all(dir.join(name)).unwrap();
        }
        for name in ["\u{451}\u{436}.txt", "\u{42f}\u{431}\u{43b}\u{43e}\u{43a}\u{43e}.txt", "\u{435}\u{436}.txt", "\u{430}\u{440}\u{431}\u{443}\u{437}.txt"] {
            fs::write(dir.join(name), "").unwrap();
        }
        // A disk that keeps a name in two parts (an older Mac volume) gives `ё` as `е` and a mark: put in the one form it is the name that was made.
        let listed: Vec<String> = names(&list(&dir)).iter().map(|name| crate::fold::form(name).into_owned()).collect();
        let want = ["\u{435}\u{436}/", "\u{451}\u{436}/", "\u{435}\u{43b}\u{438}/", "\u{451}\u{43b}\u{43a}\u{438}/", "\u{430}\u{440}\u{431}\u{443}\u{437}.txt", "\u{435}\u{436}.txt", "\u{451}\u{436}.txt", "\u{42f}\u{431}\u{43b}\u{43e}\u{43a}\u{43e}.txt"];
        assert_eq!(listed, want);
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_folder_with_too_much_in_it_says_how_much_more() {
        let dir = folder("many");
        for number in 0..MOST + 7 {
            fs::write(dir.join(format!("f{number:05}")), "").unwrap();
        }
        let listing = list(&dir);
        assert_eq!(listing.entries.len(), MOST);
        assert_eq!(listing.more, 7);
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_folder_that_is_not_there_has_nothing_in_it() {
        let listing = list(Path::new("/cursio/is/not/here/at/all"));
        assert!(listing.entries.is_empty());
        assert_eq!(listing.more, 0);
    }

    #[cfg(unix)]
    #[test]
    fn the_folders_in_a_folder_are_listed_and_not_opened() {
        #[cfg(unix)]
        use std::os::unix::fs::PermissionsExt;
        // A folder that cannot be opened is in the list all the same: it is not opened to list the one it is in.
        // (A Mac makes the user let Cursio into Desktop, Documents and Downloads when they are opened, and
        // the home folder has them.)
        let dir = folder("closed");
        fs::create_dir_all(dir.join("locked/inside")).unwrap();
        fs::create_dir_all(dir.join("open")).unwrap();
        fs::write(dir.join("file"), "").unwrap();
        fs::set_permissions(dir.join("locked"), fs::Permissions::from_mode(0o000)).unwrap();
        let listing = list(&dir);
        fs::set_permissions(dir.join("locked"), fs::Permissions::from_mode(0o755)).unwrap();
        assert_eq!(names(&listing), ["locked/", "open/", "file"]);
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn the_ignore_files_of_the_folder_and_of_the_ones_above_it_leave_out_what_they_say() {
        let dir = folder("rules");
        fs::create_dir_all(dir.join(".git/info")).unwrap();
        fs::create_dir_all(dir.join("sub/build")).unwrap();
        fs::create_dir_all(dir.join("sub/deep")).unwrap();
        fs::create_dir_all(dir.join("other")).unwrap();
        // Above the folder: a pattern for names, one for folders only, and one that takes a name back.
        fs::write(dir.join(".gitignore"), "*.log\nbuild/\n!keep.log\n").unwrap();
        fs::write(dir.join(".git/info/exclude"), "secret.txt\n").unwrap();
        for name in ["a.log", "keep.log", "b.txt", "secret.txt", "c.txt"] {
            fs::write(dir.join("sub").join(name), "").unwrap();
        }
        // Folders only: a file that is called `build` is not what `build/` says.
        fs::write(dir.join("other/build"), "").unwrap();
        // In the folder: an `.ignore` file.
        fs::write(dir.join("sub/.ignore"), "c.txt\n").unwrap();
        assert_eq!(names(&list(&dir.join("sub"))), ["deep/", ".ignore", "b.txt", "keep.log"]);
        assert_eq!(names(&list(&dir.join("other"))), ["build"]);
        // The ignore file of a folder is for what is in it, and not for the folder: it is listed where it is.
        fs::write(dir.join("sub/deep/.gitignore"), "*\n").unwrap();
        fs::write(dir.join("sub/deep/inner"), "").unwrap();
        assert!(names(&list(&dir.join("sub"))).contains(&"deep/".to_string()));
        assert!(list(&dir.join("sub/deep")).entries.is_empty());
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn the_project_is_where_the_git_folder_is_and_else_the_folder_itself() {
        let dir = folder("root");
        fs::create_dir_all(dir.join("app/.git")).unwrap();
        fs::create_dir_all(dir.join("app/src/deep")).unwrap();
        fs::create_dir_all(dir.join("plain/sub")).unwrap();
        // A worktree has a file for its `.git`.
        fs::create_dir_all(dir.join("tree/src")).unwrap();
        fs::write(dir.join("tree/.git"), "gitdir: /elsewhere").unwrap();
        assert_eq!(root_of(&dir.join("app/src/deep")), dir.join("app"));
        assert_eq!(root_of(&dir.join("app")), dir.join("app"));
        assert_eq!(root_of(&dir.join("tree/src")), dir.join("tree"));
        // Nothing above has one (the temp folder is not in a repository): the folder it is, unless remembered as a project.
        assert_eq!(root_of(&dir.join("plain/sub")), dir.join("plain/sub"));
        assert_eq!(crate::projects::files_root_of(&dir.join("plain/sub"), &[dir.join("plain")], None), dir.join("plain"));
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn the_branch_is_read_from_head_for_a_clone_a_worktree_and_a_detached_head() {
        let dir = folder("branch");
        // A clone.
        fs::create_dir_all(dir.join("clone/.git")).unwrap();
        fs::write(dir.join("clone/.git/HEAD"), "ref: refs/heads/feature/tree\n").unwrap();
        assert_eq!(branch_of(&dir.join("clone")).as_deref(), Some("feature/tree"));
        // A worktree: its `.git` is a file that says where its own folder is.
        fs::create_dir_all(dir.join("main/.git/worktrees/w")).unwrap();
        fs::write(dir.join("main/.git/worktrees/w/HEAD"), "ref: refs/heads/side\n").unwrap();
        fs::create_dir_all(dir.join("w")).unwrap();
        fs::write(dir.join("w/.git"), format!("gitdir: {}\n", dir.join("main/.git/worktrees/w").display())).unwrap();
        assert_eq!(branch_of(&dir.join("w")).as_deref(), Some("side"));
        // On a commit, not on a branch.
        fs::create_dir_all(dir.join("old/.git")).unwrap();
        fs::write(dir.join("old/.git/HEAD"), "fe2b300a1b2c3d4e5f60718293a4b5c6d7e8f901\n").unwrap();
        assert_eq!(branch_of(&dir.join("old")).as_deref(), Some("fe2b300"));
        // Not a clone, or a `HEAD` that says nothing sensible.
        fs::create_dir_all(dir.join("plain")).unwrap();
        assert_eq!(branch_of(&dir.join("plain")), None);
        fs::create_dir_all(dir.join("odd/.git")).unwrap();
        fs::write(dir.join("odd/.git/HEAD"), "who knows").unwrap();
        assert_eq!(branch_of(&dir.join("odd")), None);
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn while_a_rebase_goes_the_branch_is_the_one_it_will_put_back_and_not_the_commit_head_is_on() {
        use crate::facts::Head;
        let dir = folder("rebase-branch");
        let commit = "fe2b300a1b2c3d4e5f60718293a4b5c6d7e8f901\n";
        // A clone whose HEAD says `head`, with the state folder `state` and the name that git wrote in it (none: no such folder).
        let clone = |name: &str, head: &str, state: &str, head_name: Option<&str>| {
            let git = dir.join(name).join(".git");
            fs::create_dir_all(&git).unwrap();
            fs::write(git.join("HEAD"), head).unwrap();
            if let Some(head_name) = head_name {
                fs::create_dir_all(git.join(state)).unwrap();
                fs::write(git.join(state).join("head-name"), head_name).unwrap();
            }
            dir.join(name)
        };
        let seen = |root: &Path| (head_of(&root.join(".git")), rebasing_branch(&root.join(".git")), branch_of(root));
        // The merge rebase and the interactive one keep the name in `rebase-merge`, the one that applies patches in `rebase-apply`.
        let merge = clone("merge", commit, "rebase-merge", Some("refs/heads/feature/pill\n"));
        assert_eq!((head_of(&merge.join(".git")), branch_of(&merge).as_deref()), (Head::Branch("feature/pill".into()), Some("feature/pill")));
        assert_eq!(rebasing_branch(&merge.join(".git")).as_deref(), Some("feature/pill"));
        let apply = clone("apply", commit, "rebase-apply", Some("refs/heads/side\n"));
        assert_eq!((head_of(&apply.join(".git")), rebasing_branch(&apply.join(".git"))), (Head::Branch("side".into()), Some("side".into())));
        assert_eq!(branch_of(&apply).as_deref(), Some("side"));
        // What the Board asks of the facts: a branch that is not on a commit, so that its pull request is looked for.
        let facts = crate::facts::branch_of(&head_of(&merge.join(".git")), None, None).expect("a branch");
        assert!(!facts.detached && !facts.is_default && facts.name == "feature/pill", "{facts:?}");
        // No rebase: the commit it is, as ever; the folders of a rebase that was left behind do not move a head that is on a branch.
        let none = clone("none", commit, "rebase-merge", None);
        assert_eq!((head_of(&none.join(".git")), rebasing_branch(&none.join(".git"))), (Head::Detached("fe2b300".into()), None));
        assert_eq!(branch_of(&none).as_deref(), Some("fe2b300"));
        let left = clone("left", "ref: refs/heads/main\n", "rebase-merge", Some("refs/heads/old\n"));
        assert_eq!(seen(&left), (Head::Branch("main".into()), None, Some("main".to_string())), "no rebase goes where HEAD is on a branch");
        // A rebase begun on a commit says so, and an empty or half-written name is no name: the commit stays what it is.
        for (name, head_name) in [("loose", "detached HEAD\n"), ("empty", "\n"), ("bare", "refs/heads/\n"), ("odd", "feature\n")] {
            let root = clone(name, commit, "rebase-merge", Some(head_name));
            assert_eq!(seen(&root), (Head::Detached("fe2b300".into()), None, Some("fe2b300".into())), "{head_name:?}");
        }
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_real_rebase_that_waits_on_a_conflict_leaves_the_branch_to_be_read() {
        use crate::facts::Head;
        use std::process::Command;
        let root = folder("rebase-real");
        let git = |args: &[&str]| {
            let ok = Command::new("git")
                .args(["-c", "user.name=t", "-c", "user.email=t@t", "-c", "commit.gpgsign=false"])
                .args(args)
                .current_dir(&root)
                .stdout(Stdio::null())
                .stderr(Stdio::null())
                .status()
                .is_ok_and(|status| status.success());
            ok
        };
        let save = |text: &str, message: &str| {
            fs::write(root.join("a.txt"), text).unwrap();
            assert!(git(&["add", "a.txt"]) && git(&["commit", "-q", "-m", message]), "{message}");
        };
        assert!(git(&["init", "-q", "-b", "main"]));
        save("one\n", "one");
        assert!(git(&["checkout", "-q", "-b", "feature/pill"]));
        save("feature\n", "feature");
        assert!(git(&["checkout", "-q", "main"]));
        save("main\n", "main");
        assert!(git(&["checkout", "-q", "feature/pill"]));
        // The two sides changed the same line: the rebase stops, with HEAD on a commit.
        assert!(!git(&["rebase", "main"]), "a conflict stops it");
        let dot_git = root.join(".git");
        assert!(matches!(written_head_of(&dot_git), Head::Detached(_)), "git has no branch while it waits");
        assert_eq!(head_of(&dot_git), Head::Branch("feature/pill".into()));
        assert_eq!(branch_of(&root).as_deref(), Some("feature/pill"));
        assert!(git(&["rebase", "--abort"]));
        assert_eq!(head_of(&dot_git), Head::Branch("feature/pill".into()), "and the same when it is over");
        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn a_project_is_the_nearest_folder_with_a_git_and_never_home_or_the_root() {
        let dir = folder("project");
        fs::create_dir_all(dir.join("home/.git")).unwrap();
        fs::write(dir.join("home/.git/HEAD"), "ref: refs/heads/dotfiles\n").unwrap();
        fs::create_dir_all(dir.join("home/code/app/.git")).unwrap();
        fs::write(dir.join("home/code/app/.git/HEAD"), "ref: refs/heads/main\n").unwrap();
        fs::create_dir_all(dir.join("home/code/app/src")).unwrap();
        fs::create_dir_all(dir.join("home/notes")).unwrap();
        let home = dir.join("home");
        assert_eq!(
            project_of(&dir.join("home/code/app/src"), Some(&home)),
            Some((dir.join("home/code/app"), Some("main".to_string())))
        );
        // The dotfiles in home are no project for what has none of its own.
        assert_eq!(project_of(&dir.join("home/notes"), Some(&home)), None);
        assert_eq!(project_of(&home, Some(&home)), None);
        // Where home is not known, that one is a project like any other.
        assert_eq!(project_of(&dir.join("home/notes"), None), Some((home.clone(), Some("dotfiles".to_string()))));
        assert_eq!(project_of(Path::new("/"), None), None);
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn the_index_has_the_files_as_git_would_list_them_and_not_what_is_left_out() {
        let dir = folder("index");
        fs::create_dir_all(dir.join(".git/objects")).unwrap();
        fs::create_dir_all(dir.join("src/deep")).unwrap();
        fs::create_dir_all(dir.join("target/debug")).unwrap();
        fs::create_dir_all(dir.join(".github/workflows")).unwrap();
        fs::write(dir.join(".gitignore"), "target\n*.log\n").unwrap();
        fs::write(dir.join(".git/HEAD"), "ref: refs/heads/main\n").unwrap();
        fs::write(dir.join(".git/objects/aa"), "").unwrap();
        fs::write(dir.join("target/debug/out"), "").unwrap();
        fs::write(dir.join("build.log"), "").unwrap();
        fs::write(dir.join(".DS_Store"), "").unwrap();
        fs::write(dir.join("README.md"), "").unwrap();
        fs::write(dir.join("src/main.rs"), "").unwrap();
        fs::write(dir.join("src/deep/inner.rs"), "").unwrap();
        fs::write(dir.join(".github/workflows/ci.yml"), "").unwrap();
        assert_eq!(index(&dir), [".github/workflows/ci.yml", ".gitignore", "README.md", "src/deep/inner.rs", "src/main.rs"]);
        let _ = fs::remove_dir_all(&dir);
    }

    fn change(path: &str, mark: Mark) -> Change {
        Change { path: path.to_string(), mark, from: None }
    }

    #[test]
    fn what_git_status_says_is_read_to_changes_and_a_rename_is_one() {
        let said = b" M a.txt\0A  b.txt\0?? c.txt\0?? dir/\0R  new name.txt\0old name.txt\0D  gone.txt\0UU clash.txt\0!! ignored\0MM both.txt\0 D wiped.txt\0AM fresh.txt\0T  mode.sh\0";
        assert_eq!(
            parse_status(said),
            [
                change("a.txt", Mark::Modified),
                change("b.txt", Mark::Added),
                change("both.txt", Mark::Modified),
                change("c.txt", Mark::Untracked),
                change("clash.txt", Mark::Conflict),
                change("dir/", Mark::Untracked),
                change("fresh.txt", Mark::Added),
                change("gone.txt", Mark::Deleted),
                change("mode.sh", Mark::Modified),
                // The old name of a rename is not a change of its own; since b5168 it is kept on the new one, for the head of the file to say it.
                Change { from: Some("old name.txt".to_string()), ..change("new name.txt", Mark::Renamed) },
                change("wiped.txt", Mark::Deleted),
            ],
            "the ignored are left out, the old name of a rename is not a change but the place the new one was from, the paths are in order"
        );
        assert!(parse_status(b"").is_empty());
        assert!(parse_status(b"\0\0M\0 x").is_empty(), "what is not a line of it is not read");
    }

    /// What `gone_under` is asked about, as the strings of a window.
    fn picked_names(some: &[&str]) -> Vec<String> {
        some.iter().map(|name| name.to_string()).collect()
    }

    // This pin was of the files that git calls deleted (`gone_from_disk`), and is mended to the new fact: the disk is asked about the names that a window gives, whatever git knows of them, so a file that is new to git
    // and was deleted, and the old name of a rename, are told gone as the ones that git calls deleted were.
    #[test]
    fn a_file_is_gone_when_the_disk_says_nothing_is_there_and_not_before() {
        let dir = folder("gone");
        fs::create_dir_all(dir.join("src")).unwrap();
        // On the disk: one that a line of an ignore file would hide from its folder's list, and a plain file. Nothing here asks git, so what git would say of them (deleted, after `git rm --cached`) is not heard.
        fs::write(dir.join("src/kept.log"), "").unwrap();
        fs::write(dir.join("plain.txt"), "").unwrap();
        let asked = picked_names(&[
            "src/kept.log",
            // Not on the disk: one that was new to git and was deleted, the old name of a file that was renamed, in a folder that is there and in one that is not.
            "src/scratch.rs",
            "old_name.rs",
            "old/x.rs",
            // A file is where a folder of its path should be.
            "plain.txt/under.rs",
            "src/kept.log/under.rs",
            // Not down from the root, or not made of plain names: not looked for, whatever the disk has.
            "../outside.rs",
            "/abs/path.rs",
            "src//scratch.rs",
            "src/scratch.rs/",
            "./src/scratch.rs",
            "src/./scratch.rs",
            "",
            "src/\u{1b}[2J.rs",
            "src/broken\u{fffd}.rs",
        ]);
        assert_eq!(
            gone_under(&dir, &asked),
            ["src/scratch.rs", "old_name.rs", "old/x.rs", "plain.txt/under.rs", "src/kept.log/under.rs"],
            "only a name that the disk has nothing at is gone, in the order they were asked"
        );
        assert!(gone_under(&dir, &[]).is_empty());
        // A name that is back is no longer gone: each is looked for as the disk has it when it is asked.
        fs::write(dir.join("src/scratch.rs"), "").unwrap();
        assert_eq!(gone_under(&dir, &picked_names(&["src/scratch.rs", "old_name.rs"])), ["old_name.rs"]);
        // A project that is no folder now says nothing of what was in it.
        assert!(gone_under(&dir.join("nowhere"), &picked_names(&["a.rs"])).is_empty());
        assert!(gone_under(&dir.join("plain.txt"), &picked_names(&["a.rs"])).is_empty());
        let _ = fs::remove_dir_all(&dir);
    }

    #[cfg(unix)]
    #[test]
    fn a_name_whose_way_down_goes_through_a_link_is_not_said_to_be_gone() {
        use std::os::unix::fs::symlink;
        let (dir, outside) = (folder("gone-links"), folder("gone-links-outside"));
        fs::write(outside.join("there.txt"), "").unwrap();
        symlink(&outside, dir.join("link")).unwrap();
        symlink(dir.join("nowhere"), dir.join("dangling")).unwrap();
        assert_eq!(
            gone_under(&dir, &picked_names(&["link", "link/there.txt", "link/missing.txt", "dangling", "dangling/x", "missing.txt"])),
            ["missing.txt"],
            "a link is there, so is what is at its end, and what is not at the end of one says nothing of the project: only a name that is not there by the project's own folders is gone"
        );
        let _ = fs::remove_dir_all(&dir);
        let _ = fs::remove_dir_all(&outside);
    }

    #[cfg(unix)]
    #[test]
    fn a_folder_that_is_not_let_be_searched_says_nothing_of_what_is_in_it() {
        use std::os::unix::fs::PermissionsExt;
        let dir = folder("gone-locked");
        fs::create_dir_all(dir.join("locked")).unwrap();
        fs::write(dir.join("locked/there.txt"), "").unwrap();
        fs::set_permissions(dir.join("locked"), fs::Permissions::from_mode(0o000)).unwrap();
        // A person who may search it all the same (the superuser) is no test of this.
        let shut = fs::symlink_metadata(dir.join("locked/there.txt")).is_err_and(|error| error.kind() == std::io::ErrorKind::PermissionDenied);
        let said = gone_under(&dir, &picked_names(&["locked/there.txt", "locked/nothing.txt"]));
        fs::set_permissions(dir.join("locked"), fs::Permissions::from_mode(0o755)).unwrap();
        if shut {
            assert!(said.is_empty(), "what is in a folder that cannot be searched is not known, and not said to be gone: {said:?}");
        }
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_rename_keeps_where_it_was_from_and_nothing_else_does() {
        // A rename staged and then edited, a rename of a file in a folder, a copy (no rename: it is an added file) and a rename with the old name cut off.
        let said = b"RM src/new/b.rs\0src/old/a.rs\0C  copy.rs\0orig.rs\0 M plain.rs\0R  lonely.rs\0";
        let found = parse_status(said);
        let of = |path: &str| found.iter().find(|change| change.path == path).unwrap_or_else(|| panic!("{path} is read: {found:?}"));
        assert_eq!((of("src/new/b.rs").mark, of("src/new/b.rs").from.as_deref()), (Mark::Renamed, Some("src/old/a.rs")));
        assert_eq!((of("copy.rs").mark, of("copy.rs").from.as_deref()), (Mark::Added, None), "a copy is an added file: it was not renamed from anywhere");
        assert_eq!(of("lonely.rs").from, None, "a rename whose old name was not said has none to show");
        assert_eq!(of("plain.rs").from, None);
        assert_eq!(found.len(), 4, "the old names are no changes");
        // Across computers: a change that was not renamed is sent as it always was, and one from an older Cursio reads with no old name.
        let plain = serde_json::to_string(of("plain.rs")).unwrap();
        assert!(!plain.contains("from"), "{plain}");
        let renamed: Change = serde_json::from_str(r#"{"path":"b.rs","mark":"renamed"}"#).unwrap();
        assert_eq!(renamed.from, None);
        let round: Change = serde_json::from_str(&serde_json::to_string(of("src/new/b.rs")).unwrap()).unwrap();
        assert_eq!(round.from.as_deref(), Some("src/old/a.rs"));
    }

    #[test]
    fn changes_say_how_a_file_stands_and_how_much_of_a_folder_has_changed() {
        let changes = Changes::new(vec![
            change("README.md", Mark::Modified),
            change("src/a/deep.rs", Mark::Added),
            change("src/main.rs", Mark::Deleted),
            change("fresh/", Mark::Untracked),
            change("src/newer/", Mark::Untracked),
        ]);
        assert_eq!(changes.len(), 5);
        assert_eq!(changes.mark_of("README.md"), Some(Mark::Modified));
        assert_eq!(changes.mark_of("src/main.rs"), Some(Mark::Deleted));
        assert_eq!(changes.mark_of("src/lib.rs"), None);
        assert_eq!(changes.mark_of("src"), None, "a folder is marked only when all of it is new");
        // What is in a folder that is all new is new, and so is the folder.
        assert_eq!(changes.mark_of("fresh"), Some(Mark::Untracked));
        assert_eq!(changes.mark_of("fresh/x/y.txt"), Some(Mark::Untracked));
        assert_eq!(changes.mark_of("src/newer/z.rs"), Some(Mark::Untracked));
        assert_eq!(changes.mark_of("freshest.txt"), None, "a name that only begins as the folder does is not in it");
        assert_eq!(changes.under("src"), 3);
        assert_eq!(changes.under("src/a"), 1);
        assert_eq!(changes.under("fresh"), 0, "a folder does not count itself");
        assert_eq!(changes.under("docs"), 0);
        assert!(Changes::default().is_empty());
        assert_eq!(Mark::Conflict.letter(), "!");
    }

    /// The git of the person who runs the tests asks about a clone made here, with nothing of
    /// theirs read: a home of its own, and no config. What it said, when it could be run.
    fn git_said(dir: &Path, args: &[&str]) -> Option<std::process::Output> {
        use std::process::Command;
        let program = git()?;
        Command::new(program)
            .args(args)
            .current_dir(dir)
            .env("HOME", dir)
            .env("GIT_CONFIG_GLOBAL", crate::os_paths::null_device())
            .env("GIT_CONFIG_SYSTEM", crate::os_paths::null_device())
            .env("GIT_AUTHOR_NAME", "t")
            .env("GIT_AUTHOR_EMAIL", "t@example.com")
            .env("GIT_COMMITTER_NAME", "t")
            .env("GIT_COMMITTER_EMAIL", "t@example.com")
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::piped())
            .output()
            .ok()
    }

    fn git_in(dir: &Path, args: &[&str]) -> bool {
        git_said(dir, args).is_some_and(|said| said.status.success())
    }

    /// Whether git failed for the one reason a place can give that is not the code's: it was
    /// refused its hooks folder, which it says as `.../.git/hooks/: Operation not permitted`
    /// (the sandbox of an agent protects those). Nothing else that git says is that.
    fn hooks_refused(said: &Option<std::process::Output>) -> bool {
        said.as_ref().is_some_and(|said| {
            let stderr = String::from_utf8_lossy(&said.stderr);
            !said.status.success() && stderr.contains(".git/hooks") && stderr.contains("Operation not permitted")
        })
    }

    /// Makes `dir` a clone. Where the place refuses git its hooks folder there is none to make:
    /// that is said, as `SKIPPED`, and the answer is `false`, so that the test ends. A clone that
    /// fails in any other way is the test's to fail on.
    fn clone_in(dir: &Path) -> bool {
        let said = git_said(dir, &["init", "-q", "-b", "main"]);
        if hooks_refused(&said) {
            let test = std::thread::current();
            println!("SKIPPED: {}: git is refused its hooks folder here (Operation not permitted)", test.name().unwrap_or("a test"));
            let _ = fs::remove_dir_all(dir);
            return false;
        }
        assert!(said.is_some_and(|said| said.status.success()));
        true
    }

    #[cfg(unix)]
    #[test]
    fn git_is_told_from_a_place_that_refuses_it_its_hooks_folder_by_what_it_says() {
        let output = |code: i32, said: &str| {
            #[cfg(unix)]
            use std::os::unix::process::ExitStatusExt;
            Some(std::process::Output { status: std::process::ExitStatus::from_raw(code << 8), stdout: Vec::new(), stderr: said.as_bytes().to_vec() })
        };
        let refusal = "/private/var/folders/x/T/cursio-disk-1/.git/hooks/: Operation not permitted\n";
        assert!(hooks_refused(&output(1, refusal)));
        assert!(hooks_refused(&output(128, "fatal: cannot copy 'a.sample' to '/t/.git/hooks/a.sample': Operation not permitted")));
        // Not the refusal: git did not run, it worked, it failed for another reason, or the
        // refusal is of something else.
        assert!(!hooks_refused(&None));
        assert!(!hooks_refused(&output(0, refusal)));
        assert!(!hooks_refused(&output(1, "fatal: not a git repository")));
        assert!(!hooks_refused(&output(1, "/t/.git/hooks/: Permission denied")));
        assert!(!hooks_refused(&output(1, "/t/.git/config: Operation not permitted")));
    }

    #[test]
    fn a_real_clone_says_what_changed_and_a_folder_that_is_none_says_nothing() {
        if git().is_none() {
            return;
        }
        let dir = folder("status");
        if !clone_in(&dir) {
            return;
        }
        fs::create_dir_all(dir.join("src")).unwrap();
        fs::write(dir.join("a.txt"), "one\n").unwrap();
        fs::write(dir.join("old.txt"), "gone soon\n").unwrap();
        fs::write(dir.join("src/b.rs"), "fn b() {}\n").unwrap();
        assert!(git_in(&dir, &["add", "."]) && git_in(&dir, &["commit", "-q", "-m", "first"]));
        assert_eq!(status(&dir), Ok(Vec::new()), "a clean clone has nothing changed");

        fs::write(dir.join("a.txt"), "two\n").unwrap();
        fs::remove_file(dir.join("old.txt")).unwrap();
        fs::write(dir.join("src/c.rs"), "fn c() {}\n").unwrap();
        assert!(git_in(&dir, &["add", "src/c.rs"]));
        assert!(git_in(&dir, &["mv", "src/b.rs", "src/b2.rs"]));
        fs::write(dir.join("notes md.md"), "x").unwrap();
        fs::create_dir_all(dir.join("fresh")).unwrap();
        fs::write(dir.join("fresh/x.txt"), "x").unwrap();
        fs::write(dir.join(".gitignore"), "*.log\n").unwrap();
        fs::write(dir.join("build.log"), "x").unwrap();
        let index = fs::metadata(dir.join(".git/index")).unwrap().modified().unwrap();
        let found = status(&dir).unwrap();
        assert_eq!(
            found,
            [
                change(".gitignore", Mark::Untracked),
                change("a.txt", Mark::Modified),
                change("fresh/", Mark::Untracked),
                change("notes md.md", Mark::Untracked),
                change("old.txt", Mark::Deleted),
                // MENDED to the new fact (b5168, rule 8): a rename keeps the name it had, for the head of the file to say it.
                Change { from: Some("src/b.rs".to_string()), ..change("src/b2.rs", Mark::Renamed) },
                change("src/c.rs", Mark::Added),
            ],
            "what the ignore file leaves out is not there, a name with a space is whole, a rename says where it was from"
        );
        assert_eq!(fs::metadata(dir.join(".git/index")).unwrap().modified().unwrap(), index, "asking leaves the index alone");
        assert!(!dir.join(".git/index.lock").exists());

        // A folder that is no clone has nothing to say.
        let plain = folder("status-plain");
        assert_eq!(status(&plain), Ok(Vec::new()));
        let _ = fs::remove_dir_all(&dir);
        let _ = fs::remove_dir_all(&plain);
    }

    #[test]
    fn a_staged_file_before_the_first_commit_shows_the_work_tree_and_its_count() {
        let dir = folder("first-diff");
        if git().is_none() || !clone_in(&dir) {
            let _ = fs::remove_dir_all(&dir);
            return;
        }
        let name = "first file.rs";
        fs::write(dir.join(name), "one\n").unwrap();
        assert!(git_in(&dir, &["add", "--", name]));
        fs::write(dir.join(name), "one\ntwo\n").unwrap();
        fs::write(dir.join("untracked"), "other\n").unwrap();
        assert_eq!(crate::diff::parse(&diff_of(&dir, name).unwrap()).counts(), (2, 0));
        let counts = numstat(&dir).unwrap();
        assert_eq!(counts.len(), 1);
        assert_eq!(counts[name].added, 2);
        assert!(!git_in(&dir, &["rev-parse", "--verify", "HEAD"]));
        assert!(git_in(&dir, &["commit", "-q", "-m", "first"]));
        assert_eq!(crate::diff::parse(&diff_of(&dir, name).unwrap()).counts(), (1, 0));
        let _ = fs::remove_dir_all(dir);
    }

    #[test]
    fn what_changed_in_a_file_is_said_in_lines_and_as_a_diff() {
        use crate::diff::{self, Count};
        if git().is_none() {
            return;
        }
        let dir = folder("diff");
        if !clone_in(&dir) {
            return;
        }
        fs::write(dir.join("a.txt"), "one\ntwo\nthree\n").unwrap();
        fs::write(dir.join("logo.bin"), [0u8, 1, 2, 3]).unwrap();
        fs::write(dir.join("with space.txt"), "x\n").unwrap();
        assert!(git_in(&dir, &["add", "."]) && git_in(&dir, &["commit", "-q", "-m", "first"]));
        assert_eq!(numstat(&dir), Ok(HashMap::new()), "a clean clone has changed nothing");

        fs::write(dir.join("a.txt"), "one\nTWO\nthree\nfour\n").unwrap();
        fs::write(dir.join("logo.bin"), [0u8, 9, 9, 9, 9]).unwrap();
        fs::write(dir.join("with space.txt"), "y\n").unwrap();
        fs::write(dir.join("new.txt"), "n1\nn2\n").unwrap();
        assert!(git_in(&dir, &["add", "new.txt"]));
        fs::write(dir.join("fresh.txt"), "f1\nf2\nf3\n").unwrap();
        let counts = numstat(&dir).unwrap();
        assert_eq!(counts["a.txt"], Count { added: 2, removed: 1, binary: false });
        assert!(counts["logo.bin"].binary);
        assert_eq!(counts["with space.txt"].added, 1);
        assert_eq!(counts["new.txt"].added, 2, "a file that was added is new against the last commit");
        assert!(!counts.contains_key("fresh.txt"), "what git does not know has no count");

        let parsed = diff::parse(&diff_of(&dir, "a.txt").unwrap());
        assert_eq!(parsed.counts(), (2, 1));
        assert!(parsed.hunks[0].head.starts_with("@@ -1,3 +1,4 @@"), "{:?}", parsed.hunks[0].head);
        assert!(diff::parse(&diff_of(&dir, "logo.bin").unwrap()).binary);
        assert_eq!(diff::parse(&diff_of(&dir, "new.txt").unwrap()).counts(), (2, 0));
        assert_eq!(diff::parse(&diff_of(&dir, "with space.txt").unwrap()).counts(), (1, 1));
        assert_eq!(diff_of(&dir, "fresh.txt").unwrap(), "", "git has nothing to compare a file it does not know to");

        // A file that is new to git is read as it is.
        assert_eq!(new_file(&dir, "fresh.txt", 1000), Some(("f1\nf2\nf3\n".to_string(), 3)));
        assert_eq!(new_file(&dir, "fresh.txt", 5), Some(("f1\nf2".to_string(), 2)), "not more than was asked for");
        assert_eq!(new_file(&dir, "logo.bin", 1000), None, "a file that is not text is not read as one");
        assert_eq!(new_file(&dir, "missing.txt", 1000), None);
        assert_eq!(new_file(&dir, "..", 1000), None);

        // Only what is in the project is asked for.
        for out in ["../a.txt", "/etc/hosts", "", "a/../../b"] {
            assert!(diff_of(&dir, out).is_err(), "{out}");
            assert_eq!(new_file(&dir, out, 10), None, "{out}");
        }
        assert!(inside("src/a.rs") && inside("./a") && inside("-x") && !inside("a/../b") && !inside("/a"));

        let plain = folder("diff-plain");
        assert_eq!(numstat(&plain), Ok(HashMap::new()));
        let _ = fs::remove_dir_all(&dir);
        let _ = fs::remove_dir_all(&plain);
    }

    #[test]
    fn what_a_tab_says_of_its_folder_is_read_from_git_s_files_and_what_git_says_of_its_state() {
        use std::process::Command;
        use crate::facts::Head;
        let root = folder("facts");
        let git = |args: &[&str]| {
            let ok = Command::new("git")
                .args(["-c", "user.name=t", "-c", "user.email=t@t", "-c", "commit.gpgsign=false"])
                .args(args)
                .current_dir(&root)
                .stdout(Stdio::null())
                .stderr(Stdio::null())
                .status()
                .is_ok_and(|status| status.success());
            assert!(ok, "git {args:?}");
        };
        // Not a clone: nothing to say.
        assert_eq!(git_folder(&root), None);
        assert_eq!(branch_status(&root), None);
        git(&["init", "-q", "-b", "fix-login"]);
        assert_eq!(git_folder(&root), Some(root.join(".git")));
        assert_eq!(head_of(&root.join(".git")), Head::Branch("fix-login".to_string()), "a branch with no commit yet");
        fs::write(root.join("a.txt"), "a").unwrap();
        git(&["add", "a.txt"]);
        git(&["commit", "-q", "-m", "one"]);
        fs::write(root.join("a.txt"), "changed").unwrap();
        fs::write(root.join("new.txt"), "n").unwrap();
        let status = branch_status(&root).expect("git is here");
        assert_eq!((status.branch.as_deref(), status.detached, status.dirty, status.ahead, status.behind), (Some("fix-login"), false, 2, 0, 0));
        // On a commit and not a branch.
        git(&["checkout", "-q", "--detach"]);
        assert!(matches!(head_of(&root.join(".git")), Head::Detached(short) if short.len() == 7));
        assert!(branch_status(&root).unwrap().detached);

        // The remote's own branch is noted in a file; a linked worktree has its own git folder and shares the refs.
        let refs = root.join(".git/refs/remotes/origin");
        fs::create_dir_all(&refs).unwrap();
        fs::write(refs.join("HEAD"), "ref: refs/remotes/origin/trunk\n").unwrap();
        // Mended to the new fact: the file is read for the remote that is asked for (`origin` here), not for `origin` alone.
        assert_eq!(remote_default(&root.join(".git"), "origin"), Some("trunk".to_string()));
        git(&["worktree", "add", "-q", "-b", "side", "../cursio-disk-facts-side"]);
        let side = root.parent().unwrap().join("cursio-disk-facts-side");
        let there = git_folder(&side).expect("a linked worktree names its git folder");
        assert!(there.ends_with("worktrees/cursio-disk-facts-side"), "{there:?}");
        assert_eq!(head_of(&there), Head::Branch("side".to_string()));
        assert_eq!(remote_default(&there, "origin"), Some("trunk".to_string()));
        assert_eq!(project_default(&side, &there), Some("trunk".to_string()), "a linked worktree reads the refs of the project it was made from");
        let _ = fs::remove_dir_all(&side);
        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn the_default_branch_of_a_project_is_the_one_its_own_remote_notes_whatever_that_remote_is_called() {
        let root = folder("facts-remote");
        let git = |args: &[&str]| {
            let ok = std::process::Command::new("git")
                .args(["-c", "user.name=t", "-c", "user.email=t@t", "-c", "commit.gpgsign=false"])
                .args(args)
                .current_dir(&root)
                .stdout(Stdio::null())
                .stderr(Stdio::null())
                .status()
                .is_ok_and(|status| status.success());
            assert!(ok, "git {args:?}");
        };
        let noted = |remote: &str, branch: &str| {
            let refs = root.join(".git/refs/remotes").join(remote);
            fs::create_dir_all(&refs).unwrap();
            fs::write(refs.join("HEAD"), format!("ref: refs/remotes/{remote}/{branch}\n")).unwrap();
        };
        let (dot_git, found) = (root.join(".git"), || project_default(&root, &root.join(".git")));
        git(&["init", "-q", "-b", "main"]);
        assert_eq!(found(), None, "no remote and nothing noted");
        noted("origin", "trunk");
        assert_eq!(found(), Some("trunk".to_string()), "no remote is set up, and what a clone left of `origin` is read as it was");
        // The only remote is called `up`: its note is the project's, and the note of `origin` that is left over is not asked.
        git(&["remote", "add", "up", "https://example.invalid/up.git"]);
        noted("up", "develop");
        assert_eq!(found(), Some("develop".to_string()));
        // Two remotes and neither of them `origin`: nothing says which is the project's own.
        git(&["remote", "add", "fork", "https://example.invalid/fork.git"]);
        fs::remove_dir_all(dot_git.join("refs/remotes/origin")).unwrap();
        assert_eq!(found(), None);
        // `origin` among several is the project's own.
        git(&["remote", "add", "origin", "https://example.invalid/origin.git"]);
        noted("origin", "main");
        assert_eq!(found(), Some("main".to_string()));
        // A slash in the name of a remote is a part of it.
        for name in ["origin", "fork", "up"] {
            git(&["config", "--remove-section", &format!("remote.{name}")]);
        }
        git(&["remote", "add", "team/origin", "https://example.invalid/team.git"]);
        noted("team/origin", "release/1.x");
        assert_eq!(found(), Some("release/1.x".to_string()));
        // A name that is a way out of the refs is no remote's.
        for way_out in ["", "..", "../..", "team/../..", "/etc", "team//origin", "..\\.."] {
            assert_eq!(remote_default(&dot_git, way_out), None, "{way_out:?}");
        }
        let _ = fs::remove_dir_all(&root);
    }
}

#[cfg(test)]
mod glance_tests {
    use super::*;
    use std::fs;

    fn folder(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("cursio-glance-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[test]
    fn a_small_text_file_is_there_whole_with_its_lines_counted() {
        let dir = folder("small");
        fs::write(dir.join("a.txt"), "one\ntwo\nthree\n").unwrap();
        fs::write(dir.join("b.txt"), "one\ntwo").unwrap();
        fs::write(dir.join("empty.txt"), "").unwrap();
        let a = glance(&dir, "a.txt", GLANCE_BYTES, GLANCE_LINES).unwrap();
        assert_eq!((a.size, a.lines, a.cut, a.text.as_deref()), (14, 3, false, Some("one\ntwo\nthree\n")));
        // The last line has no end, and is a line.
        assert_eq!(glance(&dir, "b.txt", GLANCE_BYTES, GLANCE_LINES).unwrap().lines, 2);
        let empty = glance(&dir, "empty.txt", GLANCE_BYTES, GLANCE_LINES).unwrap();
        assert_eq!((empty.size, empty.lines, empty.cut, empty.text.as_deref()), (0, 0, false, Some("")));
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_file_with_a_zero_byte_is_not_text() {
        let dir = folder("binary");
        fs::write(dir.join("x.bin"), [b'M', b'Z', 0, 1, 2, 3]).unwrap();
        let glance = glance(&dir, "x.bin", GLANCE_BYTES, GLANCE_LINES).unwrap();
        assert_eq!((glance.size, glance.text, glance.lines), (6, None, 0));
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_long_file_is_cut_at_the_most_lines_and_says_so() {
        let dir = folder("lines");
        let text: String = (1..=50).map(|n| format!("line {n}\n")).collect();
        fs::write(dir.join("long.txt"), &text).unwrap();
        let glance = glance(&dir, "long.txt", GLANCE_BYTES, 20).unwrap();
        assert!(glance.cut);
        assert_eq!(glance.lines, 20);
        assert_eq!(glance.text.as_deref().map(|text| text.lines().last()), Some(Some("line 20")));
        // Exactly the most is not a cut.
        let whole = glance_of(&dir, "long.txt", 50);
        assert!(!whole.cut && whole.lines == 50);
        let _ = fs::remove_dir_all(&dir);
    }

    fn glance_of(dir: &Path, path: &str, most_lines: usize) -> Glance {
        glance(dir, path, GLANCE_BYTES, most_lines).unwrap()
    }

    #[test]
    fn a_big_file_is_cut_at_the_most_bytes_to_the_end_of_a_line() {
        let dir = folder("bytes");
        fs::write(dir.join("big.txt"), "aaaa\nbbbb\ncccc\n").unwrap();
        let glance = glance(&dir, "big.txt", 12, GLANCE_LINES).unwrap();
        assert_eq!((glance.size, glance.cut, glance.lines), (15, true, 2));
        assert_eq!(glance.text.as_deref(), Some("aaaa\nbbbb\n"));
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_line_that_is_too_long_to_show_is_cut_where_the_file_is_read_and_says_so() {
        let dir = folder("long-line");
        // A minified bundle: a line of a megabyte and a half, a short one, and one of two-byte letters.
        let long = "x".repeat(3 << 19);
        fs::write(dir.join("min.js"), format!("{long}\nshort\n{}\n", "\u{e9}".repeat(100_000))).unwrap();
        let seen = glance(&dir, "min.js", GLANCE_BYTES, GLANCE_LINES).unwrap();
        let text = seen.text.unwrap();
        let lines: Vec<&str> = text.lines().collect();
        assert_eq!((lines.len(), seen.lines), (3, 3), "the lines are the lines of the file");
        assert!(lines.iter().all(|line| line.chars().count() <= 4_100), "a line was kept whole");
        assert!(lines[0].ends_with("(line cut)") && lines[2].ends_with("(line cut)"), "{:?}", lines[0].chars().rev().take(20).collect::<String>());
        assert_eq!(lines[1], "short", "a short line is not touched");
        // A file with no line break at all, and more than is read of it, is one line.
        fs::write(dir.join("one.js"), "q".repeat(GLANCE_BYTES as usize + 50)).unwrap();
        let one = glance(&dir, "one.js", GLANCE_BYTES, GLANCE_LINES).unwrap();
        assert_eq!((one.lines, one.cut), (1, true));
        assert!(one.text.unwrap().chars().count() <= 4_100);
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn what_is_not_a_file_of_the_project_is_not_read() {
        let dir = folder("outside");
        fs::create_dir_all(dir.join("sub")).unwrap();
        fs::write(dir.join("a.txt"), "x").unwrap();
        for path in ["../a.txt", "/etc/hosts", "sub/../a.txt", ""] {
            assert!(glance(&dir, path, GLANCE_BYTES, GLANCE_LINES).is_err(), "{path} was read");
        }
        assert!(glance(&dir, "sub", GLANCE_BYTES, GLANCE_LINES).is_err());
        assert!(glance(&dir, "missing.txt", GLANCE_BYTES, GLANCE_LINES).unwrap_err().contains("cannot be read"));
        let _ = fs::remove_dir_all(&dir);
    }

    #[cfg(unix)]
    #[test]
    fn a_named_pipe_is_not_read_and_is_not_waited_for() {
        let dir = folder("fifo");
        let name = std::ffi::CString::new(dir.join("pipe").to_str().unwrap()).unwrap();
        // SAFETY: a valid C string; a named pipe that nobody writes to is made.
        assert_eq!(unsafe { libc::mkfifo(name.as_ptr(), 0o600) }, 0);
        // What git lists as new is a link to a pipe; the files tree lists the pipe itself.
        std::os::unix::fs::symlink(dir.join("pipe"), dir.join("link")).unwrap();
        let (done, finished) = std::sync::mpsc::channel();
        let root = dir.clone();
        std::thread::spawn(move || {
            let seen = ["pipe", "link"]
                .map(|path| (glance(&root, path, GLANCE_BYTES, GLANCE_LINES).is_err(), new_file(&root, path, NEW_FILE).is_none()));
            let _ = done.send(seen);
        });
        assert_eq!(finished.recv_timeout(crate::testkit::slack_for(Duration::from_secs(5))), Ok([(true, true); 2]), "a pipe was waited for");
        let _ = fs::remove_dir_all(&dir);
    }
}

#[cfg(test)]
#[path = "disk_index_tests.rs"]
mod disk_index_tests;

// A project or a folder that is too large to be read whole is not read whole, and is said to be large (`with_large`).
#[cfg(test)]
#[path = "disk_large_tests.rs"]
mod disk_large_tests;

// The home, and the folders that hold it, are too wide for the walk that makes a list of files to offer (`too_wide_to_index`).
#[cfg(test)]
#[path = "disk_wide_root_tests.rs"]
mod disk_wide_root_tests;

#[cfg(test)]
#[path = "disk_cut_tests.rs"]
mod disk_cut_tests;

// The lines of a file that is new are counted over the whole of it, and a file that is too long for that has no number (`new_file_lines`).
#[cfg(test)]
#[path = "disk_new_counted_tests.rs"]
mod disk_new_counted_tests;

#[cfg(test)]
#[path = "disk_program_doors_tests.rs"]
mod disk_program_doors_tests;

#[cfg(test)]
#[path = "disk_slow_git_tests.rs"]
mod disk_slow_git_tests;

// A folder lists what git leaves out only when asked to (`list_with`, the key `show_ignored_files`; pack_wv_set_links item 8).
#[cfg(test)]
#[path = "disk_ignored_tests.rs"]
mod disk_ignored_tests;

// A link is listed as a link, and not as a folder (`Entry::link`).
#[cfg(test)]
#[path = "disk_link_tests.rs"]
mod disk_link_tests;

// The work of a listing is bounded for a folder of a million entries, and the ignore files are asked about the name the disk has (b4923).
#[cfg(test)]
#[path = "disk_listing_bounds_tests.rs"]
mod disk_listing_bounds_tests;

// A file is marked whichever way its name is written, one character for `й` or `и` and a mark (`Changes`).
#[cfg(test)]
#[path = "disk_changes_form_tests.rs"]
mod disk_changes_form_tests;

// A git that says without end is ended where what it said is more than is kept, and not at its time.
#[cfg(test)]
#[path = "disk_at_the_bound_tests.rs"]
mod disk_at_the_bound_tests;

// The person's home as the top of a project: not walked, not asked for what is new in it, and said so once.
#[cfg(test)]
#[path = "disk_home_top_tests.rs"]
mod disk_home_top_tests;

// A file that begins with the byte order mark of UTF-16 is text, and the line that the search counts in it is the line that is shown.
#[cfg(test)]
#[path = "disk_utf16_tests.rs"]
mod disk_utf16_tests;
