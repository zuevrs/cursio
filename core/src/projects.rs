//! The model of projects and their linked worktree copies.
//!
//! What a project is, said once (git is not needed):
//! - a folder with a `.git` (a repository, `Kind::Git`);
//! - a folder that was opened with Open Folder... (`Workspace::open_folder_chosen`), `Kind::Folder`;
//! - a folder that a tab was started in (the folder the window began in, a folder picked in `⌘O` or in a new task), `Kind::Folder`.
//!
//! The last two are REMEMBERED: they are in `Recents`, which the window keeps in its `state.json` (`projects`), so that they are
//! projects after a restart too. A pane whose folder is inside a git repository, or inside a remembered folder, is in that
//! project, and the NEAREST wins: a repository inside a remembered folder is its own project, and of two remembered folders
//! the deeper one is it (`find_among`). A remembered folder that is itself inside a repository is part of that repository: the
//! repository is its project. A plain `cd` into a folder that was never opened registers nothing: the shell moving about is not
//! the person saying "this is a project", and `scan` (the folders the config names) looks for repositories only.
//!
//! A linked git worktree is a copy of its main repository's project, never a project of its own:
//! - For a normal repository (`<project>/.git/worktrees/<id>`) or a `.bare` layout (`<project>/.bare/worktrees/<id>`),
//!   the project root is `<project>`, the folder that holds the worktrees' common git directory.
//! - For a standalone bare repository (`<name>.git/worktrees/<id>`), the project root is the bare repository folder
//!   `<name>.git` itself (and `name_of` strips the trailing `.git`).
//! - A folder with no git is a `Kind::Folder` project only when it is remembered (`started` is passed to `find_in` /
//!   `project_of`), and its root stays that folder even if the shell `cd`s into a subfolder. `~` and `/` are never a project;
//!   panes started there sit under `"No project"`.

use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

/// How many projects are kept.
pub const MOST: usize = 12;

/// What a button that opens a folder says, wherever the window has one (the empty list of `⌘O`, Settings): the same words as the
/// command `Open Folder...` of the palette, in the case and with the ellipsis that a button has.
pub const OPEN_FOLDER: &str = tr_const!("Open folder\u{2026}");

/// The one line that says what a project is, in the places that list them and have none, or that explain them.
pub const WHAT_A_PROJECT_IS: &str = tr_const!("A folder you opened, or a folder with a git repository.");

/// The quiet group name for tabs, chats, and shells outside any project.
pub const NO_PROJECT: &str = tr_const!("No project");

/// What makes a folder a project: a git repository, or a plain folder that a tab or agent was started in.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Kind {
    Git,
    Folder,
}

/// A project: a folder (a git repository or not) that tabs, tasks and sessions belong to.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Project {
    pub root: PathBuf,
    pub kind: Kind,
    pub name: String,
}

/// A linked git worktree of a project: its own working folder and branch, nested under `project`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Copy {
    pub project: PathBuf,
    pub root: PathBuf,
    pub branch: Option<String>,
    pub made_by_cursio: bool,
}

/// A project, as it is when a pane's folder is looked at.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Found {
    pub root: PathBuf,
    /// The branch it is on; the first letters of the commit when it is on none.
    pub branch: Option<String>,
    pub kind: Kind,
    /// When the folder is inside a linked git worktree, the root of that copy (while `root` is the project's root).
    pub copy: Option<PathBuf>,
}

impl Found {
    pub fn new(root: PathBuf, branch: Option<String>) -> Self {
        Found { root, branch, kind: Kind::Git, copy: None }
    }

    pub fn with_copy(root: PathBuf, branch: Option<String>, copy: Option<PathBuf>) -> Self {
        Found { root, branch, kind: Kind::Git, copy }
    }

    /// The folder where git runs for this pane: the copy's folder when in a copy, or the project's root.
    pub fn worktree(&self) -> &Path {
        self.copy.as_deref().unwrap_or(&self.root)
    }

    pub fn project(&self) -> Project {
        Project {
            name: name_of(&self.root),
            root: self.root.clone(),
            kind: self.kind,
        }
    }
}

/// What a project (or copy) is called: the name of its folder, with any trailing `.git` stripped for bare repositories.
pub fn name_of(root: &Path) -> String {
    root.file_name().map_or_else(
        // The root of a disk has no name of its own: `/` on a Unix, and on Windows the drive as it is written (`C:\`).
        || if cfg!(windows) { root.display().to_string() } else { "/".to_string() },
        |name| {
            let text = name.to_string_lossy();
            match text.strip_suffix(".git") {
                Some(stem) if !stem.is_empty() => stem.to_string(),
                _ => text.into_owned(),
            }
        },
    )
}

/// Whether two paths refer to the same folder on disk (including through symlinks or macOS `/var` vs `/private/var`).
pub fn same_folder(a: &Path, b: &Path) -> bool {
    if a == b {
        return true;
    }
    match (crate::os_fs::canonical(a), crate::os_fs::canonical(b)) {
        (Ok(ca), Ok(cb)) => ca == cb,
        _ => false,
    }
}

/// `same_folder` for a look on the thread that draws the window or answers a key: the links of the two paths are followed on a thread of the disk's own and waited for a blink (`os_fs::asked_in_time`, asked under the
/// folder of `a`), so a path on a mount that does not answer holds no frame and no key. Where the disk has not answered the two are the same folder only as they are spelled.
pub fn same_folder_in_time(a: &Path, b: &Path) -> bool {
    if a == b {
        return true;
    }
    let (first, second) = (a.to_path_buf(), b.to_path_buf());
    crate::os_fs::asked_in_time("same_folder", a, move || same_folder(&first, &second)).unwrap_or(false)
}

/// The project a folder is in, when no non-git starting folder is given (`find_in(dir, None, home)`).
pub fn find(dir: &Path, home: Option<&Path>) -> Option<Found> {
    find_in(dir, None, home)
}

/// The project a folder is in, and its copy when `dir` is inside a linked worktree.
///
/// When `dir` is not inside any git repository, `started` (the folder where the tab or agent began) is checked: if
/// `started` is an existing non-git folder other than `~` or `/`, the tab stays in that `Kind::Folder` project even
/// when the shell `cd`s into a subfolder or out of it.
pub fn find_in(dir: &Path, started: Option<&Path>, home: Option<&Path>) -> Option<Found> {
    match crate::disk::git_project_of(dir, home) {
        crate::disk::GitLookup::Found(git) => Some(Found {
            root: git.root,
            branch: git.branch,
            kind: Kind::Git,
            copy: git.copy,
        }),
        crate::disk::GitLookup::Broken => None,
        crate::disk::GitLookup::None => {
            let start = started?;
            let start = crate::os_fs::canonical(start).unwrap_or_else(|_| start.to_path_buf());
            let home_canon = home.map(|h| crate::os_fs::canonical(h).unwrap_or_else(|_| h.to_path_buf()));
            if start.parent().is_none()
                || home_canon.as_deref() == Some(start.as_path())
                || home == Some(start.as_path())
                || !start.is_dir()
            {
                return None;
            }
            if !matches!(crate::disk::git_project_of(&start, home), crate::disk::GitLookup::None) {
                return None;
            }
            Some(Found {
                root: start,
                branch: None,
                kind: Kind::Folder,
                copy: None,
            })
        }
    }
}

/// The project a folder is in, given the folders that were remembered (`Recents`): the repository the folder is in, or else the
/// remembered folder that holds it, the deepest of them. A repository wins over a remembered folder that holds it (the
/// folder is one of its places, and git is what knows its changes) and a remembered folder never makes a repository that
/// is inside it anything else than its own project. A folder in none of them is in no project: moving about with `cd` is not
/// a way to make one.
pub fn find_among(dir: &Path, remembered: &[PathBuf], home: Option<&Path>) -> Option<Found> {
    find_in(dir, nearest_folder(dir, remembered), home)
}

/// The folder whose files belong to `dir`, by the same rule `find_among` uses for the top-bar chip and the left panel:
/// the worktree of the project `find_among` finds (the repository, its linked worktree copy, or the nearest remembered
/// folder), or `dir` itself when it is in no project.
pub fn files_root_of(dir: &Path, remembered: &[PathBuf], home: Option<&Path>) -> PathBuf {
    find_among(dir, remembered, home).map_or_else(|| dir.to_path_buf(), |found| found.worktree().to_path_buf())
}

/// Of the remembered folders, the one that holds `dir` and is the deepest, which is the nearest to it (the one that was
/// remembered first among two as deep, and so the later in the list).
pub fn nearest_folder<'a>(dir: &Path, remembered: &'a [PathBuf]) -> Option<&'a Path> {
    Known::new(remembered).nearest(dir)
}

/// The remembered folders with their links followed, asked of the disk once for a whole round of lookups: two hundred panes in a few dozen folders asked each remembered folder for its real path once
/// for every pane, every second and a half.
pub struct Known<'a> {
    roots: &'a [PathBuf],
    real: Vec<std::cell::OnceCell<Option<PathBuf>>>,
}

/// The most real paths that are kept (`real_notes`): a list of remembered folders is a few dozen, and when the notes are full they begin again.
const REAL_NOTED_MOST: usize = 512;

/// What the disk said of the real path of each remembered folder the last time that a pass asked it (`Known::new`): kept, so that a look on the thread that draws the window (`find_among_in_time`) asks no folder
/// again, for a remembered folder may lie on a mount that does not answer. None for a folder whose real path the disk could not say.
fn real_notes() -> std::sync::MutexGuard<'static, HashMap<PathBuf, Option<PathBuf>>> {
    static NOTES: std::sync::OnceLock<std::sync::Mutex<HashMap<PathBuf, Option<PathBuf>>>> = std::sync::OnceLock::new();
    NOTES.get_or_init(Default::default).lock().unwrap_or_else(std::sync::PoisonError::into_inner)
}

impl<'a> Known<'a> {
    pub fn new(roots: &'a [PathBuf]) -> Known<'a> {
        Known { roots, real: roots.iter().map(|_| std::cell::OnceCell::new()).collect() }
    }

    /// These folders as the last pass that asked the disk left them (`real_notes`): what the disk said of a folder is not asked of it again, and a folder that no pass has said anything of is asked, as `new` does.
    pub fn from_notes(roots: &'a [PathBuf]) -> Known<'a> {
        let notes = real_notes();
        Known { roots, real: roots.iter().map(|root| notes.get(root).map_or_else(std::cell::OnceCell::new, |real| std::cell::OnceCell::from(real.clone()))).collect() }
    }

    /// These folders with the real path of each already said, none for one that did not say it: what a pass of the window asks of the disk one folder at a time (`find_each`) hands to each look of a folder.
    fn with_real(roots: &'a [PathBuf], real: &[Option<PathBuf>]) -> Known<'a> {
        Known { roots, real: real.iter().map(|real| std::cell::OnceCell::from(real.clone())).collect() }
    }

    /// `nearest_folder` of the folders that this holds. A folder that is plainly below a remembered one (by its path) asks the disk for nothing; one that is not is compared by the real paths of both,
    /// the remembered one's asked once and the folder's once.
    pub fn nearest(&self, dir: &Path) -> Option<&'a Path> {
        let real_dir = std::cell::OnceCell::new();
        let mut nearest: Option<(&PathBuf, usize)> = None;
        for (root, real) in self.roots.iter().zip(&self.real) {
            let within = crate::os_fs::is_within(dir, root)
                || match (real.get_or_init(|| noted_real(root)), real_dir.get_or_init(|| crate::os_fs::canonical(dir).ok())) {
                    (Some(root), Some(dir)) => crate::os_fs::is_within(dir, root),
                    _ => false,
                };
            if !within {
                continue;
            }
            let depth = root.components().count();
            if nearest.is_none_or(|(_, deepest)| depth > deepest) {
                nearest = Some((root, depth));
            }
        }
        nearest.map(|(root, _)| root.as_path())
    }

    /// `find_among` of the folders that this holds.
    pub fn find(&self, dir: &Path, home: Option<&Path>) -> Option<Found> {
        find_in(dir, self.nearest(dir), home)
    }
}

/// The real path of a remembered folder, asked of the disk, and kept for the looks that do not ask it (`Known::from_notes`).
fn noted_real(root: &Path) -> Option<PathBuf> {
    let real = crate::os_fs::canonical(root).ok();
    let mut notes = real_notes();
    if notes.len() >= REAL_NOTED_MOST {
        notes.clear();
    }
    notes.insert(root.to_path_buf(), real.clone());
    real
}

/// The most main projects that are kept (`main_notes`): the folders that a window looks at are a few, and when the notes are full they begin again.
const MAINS_NOTED_MOST: usize = 256;

/// How long what the disk said of the main project of a folder is taken for what it is (`main_project_kept`).
const MAIN_NOTE_LIFE: Duration = Duration::from_secs(10);

type MainNotes = HashMap<(PathBuf, Option<PathBuf>), (PathBuf, Instant)>;

/// What the disk said of the main project of each folder that a look asked about, and when (`main_project_kept`).
fn main_notes() -> std::sync::MutexGuard<'static, MainNotes> {
    static NOTES: std::sync::OnceLock<std::sync::Mutex<MainNotes>> = std::sync::OnceLock::new();
    NOTES.get_or_init(Default::default).lock().unwrap_or_else(std::sync::PoisonError::into_inner)
}

/// `main_project_of` for a look that the window makes in every frame (the project whose Sessions a panel shows): what the disk said of a folder is kept for a few seconds and not asked again, and it is asked on a thread of its
/// own and waited for a blink (`stuck_disk`, under the folder that holds `path`), so that a folder on a mount that does not answer holds no frame. The answer is kept by the thread that asks, so a disk that is slow and not
/// stuck is asked once and the next frame has it. Where the disk has not answered the look has the last thing it said, and the folder itself where it said none.
pub fn main_project_kept(path: &Path, home: Option<&Path>) -> PathBuf {
    let key = (path.to_path_buf(), home.map(Path::to_path_buf));
    let kept = main_notes().get(&key).cloned();
    if let Some((main, at)) = &kept
        && at.elapsed() < MAIN_NOTE_LIFE
    {
        return main.clone();
    }
    let asked = key.clone();
    crate::stuck_disk::looked_in("main_project", path, move || {
        let main = main_project_of(&asked.0, asked.1.as_deref());
        let mut notes = main_notes();
        if notes.len() >= MAINS_NOTED_MOST {
            notes.clear();
        }
        notes.insert(asked, (main.clone(), Instant::now()));
        main
    })
    .unwrap_or_else(|| kept.map_or_else(|| path.to_path_buf(), |(main, _)| main))
}

/// `find_among` for a look on the thread that draws the window or answers a key or a click (a new tab, the agent that a new Thread takes): asked on a thread of the disk's own and waited for a blink (`stuck_disk`, under the
/// folder that holds `dir`), and the remembered folders are compared as the last pass that asked the disk left them (`Known::from_notes`), not asked again, for one of them may lie on a mount that does not answer. None
/// where the disk has not answered: the folder is in no project for that look, and the window's own look at its panes finds the project when the disk answers (a pass asks every remembered folder, away from the window).
pub fn find_among_in_time(dir: &Path, remembered: &[PathBuf], home: Option<&Path>) -> Option<Found> {
    let (asked, known, home) = (dir.to_path_buf(), remembered.to_vec(), home.map(Path::to_path_buf));
    crate::stuck_disk::looked_in("project_of", dir, move || Known::from_notes(&known).find(&asked, home.as_deref())).flatten()
}

/// `find_in` for the same looks, with `started` the folder where the tab or the agent began.
pub fn find_in_time(dir: &Path, started: Option<&Path>, home: Option<&Path>) -> Option<Found> {
    let (asked, started, home) = (dir.to_path_buf(), started.map(Path::to_path_buf), home.map(Path::to_path_buf));
    crate::stuck_disk::looked_in("project_of", dir, move || find_in(&asked, started.as_deref(), home.as_deref())).flatten()
}

/// `find_among` for each of the folders that one pass of the window asks about (`asked`: the folder, and whatever the caller knows it by), asked away from the window's thread, each folder once however many panes are in it.
/// Every remembered folder and every folder of the pass is asked of the disk on a thread of its own and waited for `patience` (`stuck_disk`, under the folder itself), because the pass is one for all the panes, and a folder
/// on a mount that does not answer held all the others' project and branch until the system gave up. A folder that did not answer has no entry in what comes back, so that its pane is left as it was; one that answered
/// that it is in no project has an entry with none. A remembered folder that did not answer is compared by its path only.
pub fn find_each<K>(asked: Vec<(K, PathBuf)>, remembered: &[PathBuf], home: Option<&Path>, patience: Duration) -> Vec<(K, Option<Found>)> {
    use crate::stuck_disk::{place_of, within};
    let real: Vec<Option<PathBuf>> = remembered
        .iter()
        .map(|root| {
            let root_asked = root.clone();
            within(&place_of("remembered", root), patience, move || noted_real(&root_asked)).flatten()
        })
        .collect();
    let mut looked: HashMap<PathBuf, Option<Option<Found>>> = HashMap::new();
    asked
        .into_iter()
        .filter_map(|(key, dir)| {
            let said = looked
                .entry(dir)
                .or_insert_with_key(|dir| {
                    let (dir_asked, roots, real, home) = (dir.clone(), remembered.to_vec(), real.clone(), home.map(Path::to_path_buf));
                    within(&place_of("followed", dir), patience, move || Known::with_real(&roots, &real).find(&dir_asked, home.as_deref()))
                })
                .clone()?;
            Some((key, said))
        })
        .collect()
}

/// What a root is by what is in it: a `.git` makes it a repository, and a folder without one is a plain folder.
pub fn kind_of(root: &Path) -> Kind {
    if root.join(".git").exists() { Kind::Git } else { Kind::Folder }
}

/// Resolves `dir` (and optional starting folder `started`) into `(Project, Option<Copy>)`.
pub fn project_of(dir: &Path, started: Option<&Path>, home: Option<&Path>) -> Option<(Project, Option<Copy>)> {
    match crate::disk::git_project_of(dir, home) {
        crate::disk::GitLookup::Found(git) => {
            let project = Project {
                name: name_of(&git.root),
                root: git.root.clone(),
                kind: Kind::Git,
            };
            let copy = git.copy.map(|copy_root| Copy {
                project: git.root,
                root: copy_root,
                branch: git.branch,
                made_by_cursio: git.made_by_cursio,
            });
            Some((project, copy))
        }
        crate::disk::GitLookup::Broken => None,
        crate::disk::GitLookup::None => {
            let found = find_in(dir, started, home)?;
            Some((found.project(), None))
        }
    }
}

/// Lists the live linked-worktree copies of `project` directly from `<git-common-dir>/worktrees/*/gitdir` and `HEAD`.
pub fn copies_of(project: &Path) -> Vec<Copy> {
    crate::disk::copies_of(project)
}

/// Infers `(project_root, copy_root)` from `path`, either from git's worktree metadata on disk or, when the copy was
/// archived (or lives on another machine), from Cursio's `<parent>/<project>-worktrees/<copy>` folder convention.
pub fn infer_copy_root(path: &Path) -> Option<(PathBuf, PathBuf)> {
    if let crate::disk::GitLookup::Found(git) = crate::disk::git_project_of(path, None)
        && let Some(copy) = git.copy
    {
        return Some((git.root, copy));
    }
    let mut at = Some(path);
    while let Some(here) = at {
        if let Some(holder) = here.parent()
            && let Some(holder_name) = holder.file_name().and_then(|n| n.to_str())
            && let Some(proj_name) = holder_name.strip_suffix("-worktrees")
            && !proj_name.is_empty()
            && let Some(grand) = holder.parent()
        {
            let proj = grand.join(proj_name);
            let proj = crate::os_fs::canonical(&proj).unwrap_or(proj);
            return Some((proj, here.to_path_buf()));
        }
        at = here.parent();
    }
    None
}

/// Maps a saved project or copy path (`kept_with`, `projects`, `folded`) to its main project root.
pub fn main_project_of(path: &Path, home: Option<&Path>) -> PathBuf {
    if let Some((project, _)) = project_of(path, None, home) {
        return project.root;
    }
    if let Some((project, _)) = infer_copy_root(path) {
        return project;
    }
    crate::os_fs::canonical(path).unwrap_or_else(|_| path.to_path_buf())
}

/// When `cwd` is inside a copy (live or archived) of `project`, returns that copy's short name.
pub fn copy_name_in(project: &Path, cwd: &Path) -> Option<String> {
    copy_name_among(&copies_of(project), project, cwd, &mut RealRoots::default())
}

/// Where the links of the root of each copy lead, followed the first time a folder is held against it and kept for as long as the copies are the same: a folder is held against the copies one
/// after the other, and following every root again for every folder is a hundred copies and a hundred folders making ten thousand looks at the disk.
#[derive(Default)]
struct RealRoots {
    real: HashMap<PathBuf, Option<PathBuf>>,
    /// How many places were followed, for a test to count.
    #[cfg(any(test, test_support))]
    followed: usize,
}

impl RealRoots {
    /// The real path of `path`, as `canonical` says it: none for a place that is gone.
    fn follow(&mut self, path: &Path) -> Option<PathBuf> {
        #[cfg(any(test, test_support))]
        {
            self.followed += 1;
        }
        crate::os_fs::canonical(path).ok()
    }

    /// The real path of the root of a copy, followed once.
    fn of(&mut self, root: &Path) -> Option<&Path> {
        if !self.real.contains_key(root) {
            let real = self.follow(root);
            self.real.insert(root.to_path_buf(), real);
        }
        self.real.get(root).and_then(|real| real.as_deref())
    }
}

/// What `contains` says of the root of a copy and a folder, with the links of the root followed once for the list (`roots`) and those of the folder, which `real_dir` holds, once for all the copies. A
/// folder that is in the copy as it is spelled follows no link at all.
fn held_by(root: &Path, dir: &Path, real_dir: &mut Option<Option<PathBuf>>, roots: &mut RealRoots) -> bool {
    if crate::os_fs::is_within(dir, root) {
        return true;
    }
    let Some(real_dir) = real_dir.get_or_insert_with(|| roots.follow(dir)).as_deref() else { return false };
    roots.of(root).is_some_and(|real_root| crate::os_fs::is_within(real_dir, real_root))
}

/// `copy_name_in` for the copies of `project` that were read from the disk already.
fn copy_name_among(copies: &[Copy], project: &Path, cwd: &Path, roots: &mut RealRoots) -> Option<String> {
    let mut real_cwd = None;
    for copy in copies {
        if copy.root != project && held_by(&copy.root, cwd, &mut real_cwd, roots) {
            return Some(name_of(&copy.root));
        }
    }
    if let Some((inferred_proj, copy_root)) = infer_copy_root(cwd)
        && same_folder(&inferred_proj, project)
    {
        return Some(name_of(&copy_root));
    }
    None
}

/// What a list that says the copy of each of its rows keeps for as long as the list lives: which copies the project has, read from the disk once, where the links of their roots lead, followed once,
/// and the words of `copy_name_in` for each folder that was asked about, asked once. Nothing tells the list that a copy is made or taken away (the folder watch hears the index, the head and the refs, not the entries that git keeps for the
/// copies), so `refresh` looks at those entries, once for each frame and not once for each row, and lets go of what was kept when they are not the ones it was made from.
pub struct CopyNames {
    project: PathBuf,
    /// Where git keeps an entry for each copy: none for a folder that is no main repository, which has no copies to be made.
    entries: Option<PathBuf>,
    kept: std::cell::RefCell<Kept>,
}

#[derive(Default)]
struct Kept {
    /// The names of the entries that `copies` and `words` were made from.
    seen: Vec<std::ffi::OsString>,
    copies: Option<Vec<Copy>>,
    words: HashMap<PathBuf, Option<String>>,
    /// Where the links of the roots of `copies` lead. Only the thread of the disk that makes the words locks it, never the thread of the window, so that a disk that does not answer holds no frame
    /// here; a list that is let go (`refresh`) takes a new one.
    roots: std::sync::Arc<std::sync::Mutex<RealRoots>>,
}

impl CopyNames {
    pub fn new(project: &Path) -> Self {
        let entries = crate::disk::copy_entries_dir(project);
        // A disk that does not answer has no names to keep: the first look of `refresh` that it does answer makes the words again.
        let seen = entries.as_deref().and_then(crate::disk::entry_names).unwrap_or_default();
        CopyNames { project: project.to_path_buf(), entries, kept: std::cell::RefCell::new(Kept { seen, ..Kept::default() }) }
    }

    /// Looks at the entries that git keeps for the copies: when a copy was made or taken away since what was kept was made, it is let go. A disk that does not answer within a blink leaves what was kept
    /// as it is, and is looked at again at the next frame.
    pub fn refresh(&self) {
        let Some(entries) = &self.entries else { return };
        let Some(seen) = crate::disk::entry_names(entries) else { return };
        let mut kept = self.kept.borrow_mut();
        if kept.seen != seen {
            *kept = Kept { seen, ..Kept::default() };
        }
    }

    /// The words of `copy_name_in` for `cwd`, in the project of this list. The disk is asked on a thread of its own and waited for a blink (`stuck_disk`, under the project): where it has not
    /// answered there are no words for now, and nothing is kept of it, so that the next look asks again.
    pub fn name_in(&self, cwd: &Path) -> Option<String> {
        let roots = std::sync::Arc::clone(&self.kept.borrow().roots);
        self.words_by(cwd, move |project, kept, folder| {
            let copies = kept.unwrap_or_else(|| copies_of(&project));
            let mut roots = roots.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
            let words = copy_name_among(&copies, &project, &folder, &mut roots);
            (copies, words)
        })
        .flatten()
    }

    /// `name_in` with the reading of the disk given: `ask` is handed the project, the copies that the list kept (none before the first look) and the folder, and says the copies and the words. None where
    /// the disk did not answer within a blink; what it says is kept.
    fn words_by(
        &self,
        cwd: &Path,
        ask: impl FnOnce(PathBuf, Option<Vec<Copy>>, PathBuf) -> (Vec<Copy>, Option<String>) + Send + 'static,
    ) -> Option<Option<String>> {
        if let Some(words) = self.kept.borrow().words.get(cwd) {
            return Some(words.clone());
        }
        let (project, copies, folder) = (self.project.clone(), self.kept.borrow().copies.clone(), cwd.to_path_buf());
        // A test counts the asks of the disk on the thread that makes them: the ones that the thread of the disk makes are counted here, as they were when this thread made them.
        #[cfg(any(test, test_support))]
        let told = crate::stuck_disk::looked("copy-names", &self.project, move || crate::disk::counted(move || ask(project, copies, folder)))
            .inspect(|(_, asks)| crate::disk::count_here(*asks))
            .map(|(said, _)| said);
        #[cfg(not(any(test, test_support)))]
        let told = crate::stuck_disk::looked("copy-names", &self.project, move || ask(project, copies, folder));
        let (copies, words) = told?;
        let mut kept = self.kept.borrow_mut();
        kept.copies = Some(copies);
        kept.words.insert(cwd.to_path_buf(), words.clone());
        Some(words)
    }

    /// Whether `cwd` belongs to the project of this list: inside the project itself, or inside a live or archived copy of it. The copies are read once and each folder is asked about once, as
    /// `name_in` has it; where the disk does not answer, how the folders are spelled says.
    pub fn holds(&self, cwd: &Path) -> bool {
        contains(&self.project, cwd) || self.name_in(cwd).is_some()
    }
}

/// Whether `cwd` belongs to `project` (either inside `project` itself, or inside a live or archived copy of `project`). One folder against one project: the copies are read for this
/// call. A pass over many folders keeps a `CopyNames` and asks `holds`; this is for a caller that has one folder (the accounts' list of the folder's project, which came to main
/// after the pass that moved the others to `holds`).
pub fn belongs_to(project: &Path, cwd: &Path) -> bool {
    contains(project, cwd) || copy_name_in(project, cwd).is_some()
}

/// A path as it is said to a person: the home folder is `~`. A share or a device of Windows is said as it is written, and no disk is asked about it (`below_home_by_links`).
pub fn shown(path: &Path, home: Option<&Path>) -> String {
    if let Some(home) = home {
        if let Ok(rest) = path.strip_prefix(home) {
            return if rest.as_os_str().is_empty() { "~".to_string() } else { crate::os_paths::tilde_form(rest) };
        }
        if let Some(rest) = below_home_by_links(path, home) {
            return if rest.as_os_str().is_empty() { "~".to_string() } else { crate::os_paths::tilde_form(&rest) };
        }
    }
    crate::os_fs::said(path)
}

/// What lies below the home folder when the links of `path` and of `home` are followed, for a path that is not below it as it is spelled (`/private/var/..` for `/var/..`, a drive that is mapped). Where the path is a folder
/// of a project that is on a disk that does not answer, the thread that draws the window must not wait for the links: the disk is asked once, on a thread of its own and for a blink (`os_fs::asked_in_time`), and what it says is
/// kept, so that the rows of a list ask it no more at each frame. A path that the disk has not answered for is said as it is spelled, and asked about again the next time.
///
/// A share or a device of Windows (`os_fs::is_far`) is not asked about at all, unless the home folder is on that share itself (`os_fs::is_far_from`): to ask the disk about one is to go to the network, with the name of the person
/// and a hash of the password, for each row of a list and, while the share did not answer in time, at each frame again. It is said as it is written, as it was whenever the share did not answer.
fn below_home_by_links(path: &Path, home: &Path) -> Option<PathBuf> {
    type Told = std::collections::HashMap<(PathBuf, PathBuf), Option<PathBuf>>;
    /// The most answers that are kept: a list of projects is a few dozen, and when the notes are full they begin again.
    const TOLD_MOST: usize = 512;
    static TOLD: std::sync::OnceLock<std::sync::Mutex<Told>> = std::sync::OnceLock::new();
    if crate::os_fs::is_far_from(path, Some(home)) {
        return None;
    }
    let told = || TOLD.get_or_init(Default::default).lock().unwrap_or_else(std::sync::PoisonError::into_inner);
    let key = (path.to_path_buf(), home.to_path_buf());
    if let Some(known) = told().get(&key) {
        return known.clone();
    }
    let (asked_path, asked_home) = key.clone();
    let rest = crate::os_fs::asked_in_time("shown", path, move || {
        let (real, real_home) = (crate::os_fs::canonical(&asked_path).ok()?, crate::os_fs::canonical(&asked_home).ok()?);
        real.strip_prefix(&real_home).ok().map(Path::to_path_buf)
    })?;
    let mut told = told();
    if told.len() >= TOLD_MOST {
        told.clear();
    }
    told.insert(key, rest.clone());
    rest
}

/// Whether a folder is the project or inside it.
pub fn contains(root: &Path, dir: &Path) -> bool {
    if crate::os_fs::is_within(dir, root) {
        return true;
    }
    match (crate::os_fs::canonical(root), crate::os_fs::canonical(dir)) {
        (Ok(croot), Ok(cdir)) => crate::os_fs::is_within(&cdir, &croot),
        _ => false,
    }
}

/// The folder that is named in the config (`~/Projects`): `~` is the home
/// folder. A name that is neither from the home folder nor from the root of the
/// disk is no folder here.
pub fn expand_root(named: &str, home: Option<&Path>) -> Option<PathBuf> {
    let named = named.trim();
    match crate::os_paths::tilde_below(named) {
        Some(rest) => home.map(|home| crate::os_paths::below(home, rest)),
        // On Windows a root of the disk is `D:\Code`.
        None if crate::os_paths::is_rooted(named) => Some(PathBuf::from(named)),
        None => None,
    }
}

/// How many folders are looked into for projects, in all: a folder that is
/// huge (or slow) is not to hold the window up.
const SCAN_LOOKS: usize = 600;

/// How far below a folder that was named a project is looked for: `~/code/app`
/// is one step, `~/code/work/app` two.
const SCAN_DEPTH: usize = 2;

/// What a build leaves, and what an editor or a package manager keeps: not worth
/// looking into for a project.
const NOT_LOOKED_INTO: [&str; 5] = ["node_modules", "target", "build", "dist", "vendor"];

/// The projects in the folders that were named: the folders in them, down to
/// two steps, that have a `.git` of their own (never a linked worktree copy),
/// as their names sort. A folder that is a project is one, and what is in it is
/// not looked into. Folders whose names begin with a dot are not looked into,
/// nor are links, and nor are the ones that a build leaves. The home folder is
/// none, whatever its dotfiles are in.
pub fn scan(roots: &[PathBuf], home: Option<&Path>) -> Vec<PathBuf> {
    let mut found: Vec<PathBuf> = Vec::new();
    let mut looks = 0;
    for root in roots {
        look_for_projects(root, home, 0, &mut looks, &mut found);
    }
    found.sort_by_cached_key(|root| (crate::fold::order_key(&name_of(root)), root.clone()));
    found.dedup();
    found
}

fn look_for_projects(dir: &Path, home: Option<&Path>, depth: usize, looks: &mut usize, found: &mut Vec<PathBuf>) {
    if *looks >= SCAN_LOOKS {
        return;
    }
    *looks += 1;
    if !home.is_some_and(|h| same_folder(dir, h)) && dir.join(".git").exists() {
        if crate::disk::is_main_repo(dir) {
            found.push(dir.to_path_buf());
        }
        return;
    }
    if depth >= SCAN_DEPTH {
        return;
    }
    let Ok(entries) = std::fs::read_dir(dir) else {
        return;
    };
    let mut inside: Vec<PathBuf> = entries
        .flatten()
        .filter(|entry| entry.file_type().is_ok_and(|kind| kind.is_dir()))
        .filter(|entry| {
            let name = entry.file_name();
            let name = name.to_string_lossy();
            !name.starts_with('.') && !NOT_LOOKED_INTO.contains(&name.as_ref())
        })
        .map(|entry| entry.path())
        .collect();
    inside.sort();
    for sub in inside {
        look_for_projects(&sub, home, depth + 1, looks, found);
    }
}

/// The folders that are likely to be where projects live, and are there, and
/// are not named yet: what the settings offer. They are looked for in the home
/// folder only, and none is one that macOS asks to be allowed into.
pub fn usual_roots(home: &Path, named: &[PathBuf]) -> Vec<PathBuf> {
    ["Projects", "Developer", "code", "dev", "src", "work", "repos", "git", "workspace", "ws"]
        .into_iter()
        .map(|name| home.join(name))
        .filter(|folder| folder.is_dir() && !named.iter().any(|known| crate::os_fs::same_place(known, folder)))
        .collect()
}

/// The projects that were worked in lately, the latest first.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Recents {
    list: Vec<PathBuf>,
}

impl Recents {
    /// What was kept: each once, and no more than are kept. A folder is once whatever its spelling where the system reads two spellings as one
    /// (`C:\Work` and `c:/work` on Windows).
    pub fn new(saved: &[PathBuf]) -> Recents {
        let mut list: Vec<PathBuf> = Vec::new();
        for path in saved {
            if !list.iter().any(|known| crate::os_fs::same_place(known, path)) {
                list.push(path.clone());
            }
        }
        list.truncate(MOST);
        Recents { list }
    }

    pub fn list(&self) -> &[PathBuf] {
        &self.list
    }

    /// Makes a project the latest. Whether the order changed is the answer.
    pub fn touch(&mut self, root: &Path) -> bool {
        if self.list.first().is_some_and(|first| crate::os_fs::same_place(first, root)) {
            return false;
        }
        self.list.retain(|path| !crate::os_fs::same_place(path, root));
        self.list.insert(0, root.to_path_buf());
        self.list.truncate(MOST);
        true
    }

    /// Knows a project without it being the latest: it goes behind the
    /// others, when there is room. Whether it was new is the answer.
    pub fn know(&mut self, root: &Path) -> bool {
        if self.list.len() >= MOST || self.list.iter().any(|path| crate::os_fs::same_place(path, root)) {
            return false;
        }
        self.list.push(root.to_path_buf());
        true
    }

    /// Lets a project go, as when its folder is not there any more.
    pub fn forget(&mut self, root: &Path) -> bool {
        let before = self.list.len();
        self.list.retain(|path| !crate::os_fs::same_place(path, root));
        self.list.len() != before
    }
}

/// The projects the list of `⌘O` offers: the ones that were worked in lately (repositories and remembered folders, the latest
/// first), then the repositories that were found in the folders the config names, each once. A folder that is not there any more
/// is left out without a word: it is no error to have moved or deleted a project, and it comes back when the folder does.
///
/// The window asks it where it draws or answers a key (the palette, Settings, the folder pickers), so the disk is not asked on its thread: the roots are asked about together on threads of the disk's own and
/// waited for a blink (`disk_seen::Seen`), a question for each folder that holds some of them. A root whose disk has not answered is what it was said to be the last time, and left out if it never was. A share of
/// Windows is not asked about (`os_fs::is_far`: to ask is to go to the network, with the name of the person), and stays listed as it was remembered. What the disk said is kept in the `notes` of the window
/// that asks.
///
/// One folder is one line however it was written (through a link, as `/private/var` or `/var`, in another case where the disk reads two as one): the line that was worked in last, the first of `recent`, is the one
/// that stays. A folder of a linked Worktree is a place of its project, so it is listed as the project and never as one of its own. Two folders that only share a name are two lines.
///
/// Built for the tests alone: the window asks `listed_with`, which also leaves out the projects that a person took out of the list.
#[cfg(any(test, test_support))]
pub fn listed(notes: &crate::disk_seen::Notes, recent: &[PathBuf], scanned: &[PathBuf]) -> Vec<PathBuf> {
    listed_with(notes, recent, scanned, |_| true)
}

/// `listed`, leaving out the roots that `keep` says no to (the projects that a person took out of the list). It is asked before a root claims its folder, so that a spelling that was taken out does not hide the
/// one that was not, and a project that was taken out is not listed in the place of its Worktree either.
pub fn listed_with(notes: &crate::disk_seen::Notes, recent: &[PathBuf], scanned: &[PathBuf], keep: impl Fn(&Path) -> bool) -> Vec<PathBuf> {
    let roots: Vec<&PathBuf> = recent.iter().chain(scanned.iter().filter(|root| !recent.iter().any(|known| crate::os_fs::same_place(known, root)))).collect();
    let seen = crate::disk_seen::Seen::by_folder(notes, roots.iter().map(|root| (*root).clone()).collect());
    let there: Vec<PathBuf> = roots.into_iter().filter(|root| crate::os_fs::is_far(root) || seen.is_dir(root)).cloned().collect();
    let told = one_place::of(&there);
    // Each line with the folder it really is, as the disk said it (a root that it did not answer for is the folder it is written as).
    let mut all: Vec<(PathBuf, PathBuf)> = Vec::new();
    for root in there {
        let (line, real) = match told.get(&root) {
            Some(one_place::Place { project: Some(project), .. }) => (project.clone(), project.clone()),
            Some(place) => (root.clone(), place.real.clone()),
            None => (root.clone(), root),
        };
        if keep(&line) && !all.iter().any(|(known, known_real)| crate::os_fs::same_place(known, &line) || *known_real == real) {
            all.push((line, real));
        }
    }
    all.into_iter().map(|(line, _)| line).collect()
}

/// How long the start of a window waits, in all, for the folders that its layout names to say whether they are there (`dirs_within`).
pub const FOLDER_WITHIN: Duration = Duration::from_millis(500);

/// Which of `dirs` are folders, asked of the disk together (a thread for each) and waited for until `within` is up, in all: `true` for one
/// that is, `false` for one that is not, and no entry for one that had not answered by then. A folder on a network share that is gone holds
/// the one that asks for the system's own time-out, which is half a minute and more, and a window that asked on the thread that draws it
/// stood still before it was on the screen (b1624). What a missing answer means is for the caller to say: a pane that is to begin in the
/// folder takes it for gone, and the lock or the colour of a project takes it for there.
pub fn dirs_within(dirs: &[PathBuf], within: Duration) -> HashMap<PathBuf, bool> {
    asked_together(dirs.to_vec(), within, |dir| dir.is_dir())
}

/// The main project of each of `paths` (`main_project_of`) and where `home` is for real (it may be a link), asked of the disk together and waited for until `within` is up, in all: the layout file names its folders by the dozen
/// and the window reads it before there is a window, so a folder on a share that is gone must hold the start for one wait and no more (b1624 did it for the folders that the window is made with). A folder that had not answered by
/// then has no entry, and stays as it was saved.
pub fn mains_within(paths: &[PathBuf], home: Option<&Path>, within: Duration) -> (HashMap<PathBuf, PathBuf>, Option<PathBuf>) {
    // The key says what is asked: true for where `home` is for real, false for the main project of a folder.
    let mut keys: Vec<(bool, PathBuf)> = paths.iter().map(|path| (false, path.clone())).collect();
    keys.extend(home.map(|home| (true, home.to_path_buf())));
    let asked_home = home.map(Path::to_path_buf);
    let mut found = asked_together(keys, within, move |(real, path)| {
        if *real { crate::os_fs::canonical(path).unwrap_or_else(|_| path.clone()) } else { main_project_of(path, asked_home.as_deref()) }
    });
    let real_home = home.and_then(|home| found.remove(&(true, home.to_path_buf())));
    (found.into_iter().map(|((_, path), main)| (path, main)).collect(), real_home)
}

/// `ask` of each of `keys` on a thread of its own, and the answers that are in when `within` is up. A thread whose ask is not over then
/// ends by itself when it is.
fn asked_together<K, V>(keys: Vec<K>, within: Duration, ask: impl Fn(&K) -> V + Send + Sync + 'static) -> HashMap<K, V>
where
    K: Eq + std::hash::Hash + Send + 'static,
    V: Send + 'static,
{
    let until = Instant::now() + within;
    let ask = std::sync::Arc::new(ask);
    let (tell, hear) = std::sync::mpsc::channel();
    let asked = keys.len();
    for key in keys {
        let (ask, tell) = (ask.clone(), tell.clone());
        std::thread::spawn(move || {
            let answer = ask(&key);
            let _ = tell.send((key, answer));
        });
    }
    drop(tell);
    let mut found = HashMap::new();
    for _ in 0..asked {
        let Some(wait) = until.checked_duration_since(Instant::now()) else { break };
        match hear.recv_timeout(wait) {
            Ok((key, answer)) => {
                found.insert(key, answer);
            }
            Err(_) => break,
        }
    }
    // What came in while the last wait ended is there too.
    while let Ok((key, answer)) = hear.try_recv() {
        found.insert(key, answer);
    }
    found
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;

    /// The root of a disk as a pane sits at it: `/` on a Unix, and on Windows the drive (`C:\`), where `/` is the root of whatever disk the program is on and no place that a pane is at.
    fn disk_root() -> PathBuf {
        PathBuf::from(if cfg!(windows) { r"C:\" } else { "/" })
    }

    fn folder(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("cursio-projects-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        crate::os_fs::canonical(&dir).unwrap_or(dir)
    }

    fn git(cwd: &Path, args: &[&str]) {
        let out = std::process::Command::new("git")
            .current_dir(cwd)
            .args(args)
            .env("GIT_CONFIG_GLOBAL", "/dev/null")
            .env("GIT_CONFIG_SYSTEM", "/dev/null")
            .env("GIT_CONFIG_NOSYSTEM", "1")
            .env("GIT_AUTHOR_NAME", "Test")
            .env("GIT_AUTHOR_EMAIL", "test@example.invalid")
            .env("GIT_COMMITTER_NAME", "Test")
            .env("GIT_COMMITTER_EMAIL", "test@example.invalid")
            .output()
            .unwrap();
        assert!(out.status.success(), "git {args:?} failed: {}", String::from_utf8_lossy(&out.stderr));
    }

    fn init_repo(path: &Path) {
        fs::create_dir_all(path).unwrap();
        git(path, &["init", "-q", "-b", "main"]);
        fs::write(path.join("README.md"), "hello\n").unwrap();
        git(path, &["add", "README.md"]);
        git(path, &["commit", "-q", "-m", "initial"]);
    }

    #[test]
    fn the_project_is_the_nearest_folder_up_with_a_git_and_its_branch_is_told() {
        let dir = folder("find");
        fs::create_dir_all(dir.join("app/.git")).unwrap();
        fs::create_dir_all(dir.join("app/src/deep")).unwrap();
        fs::write(dir.join("app/.git/HEAD"), "ref: refs/heads/feature/x\n").unwrap();
        fs::create_dir_all(dir.join("plain/sub")).unwrap();
        let found = find(&dir.join("app/src/deep"), None).unwrap();
        assert_eq!(found.root, dir.join("app"));
        assert_eq!(found.branch.as_deref(), Some("feature/x"));
        assert_eq!(found.kind, Kind::Git);
        assert_eq!(found.copy, None);
        assert_eq!(name_of(&found.root), "app");
        // The folder itself, too.
        assert_eq!(find(&dir.join("app"), None).map(|found| found.root), Some(dir.join("app")));
        // A folder that is in none is in none.
        assert_eq!(find(&dir.join("plain/sub"), None), None);
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_worktree_is_a_copy_of_its_project_and_a_detached_head_shows_the_commit() {
        let dir = folder("worktree");
        fs::create_dir_all(dir.join("main/.git/worktrees/side")).unwrap();
        fs::create_dir_all(dir.join("side/src")).unwrap();
        fs::write(dir.join("main/.git/worktrees/side/HEAD"), "0123456789abcdef0123456789abcdef01234567\n").unwrap();
        fs::write(dir.join("side/.git"), format!("gitdir: {}\n", dir.join("main/.git/worktrees/side").display())).unwrap();
        let found = find(&dir.join("side/src"), None).unwrap();
        assert_eq!(found.root, dir.join("main"));
        assert_eq!(found.copy, Some(dir.join("side")));
        assert_eq!(found.worktree(), dir.join("side"));
        assert_eq!(found.copy.as_deref().map(name_of).as_deref(), Some("side"));
        assert_eq!(found.branch.as_deref(), Some("0123456"));
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn linked_worktrees_from_cursio_and_from_git_resolve_to_the_main_project_and_list_as_copies() {
        let dir = folder("real-worktrees");
        let app = dir.join("app");
        init_repo(&app);

        // 1. A copy made through Cursio's own worktree module (`cursio-task` marker + `cursio/` branch).
        let proj = crate::worktree::look(&app).unwrap();
        let plan = crate::worktree::plan(
            &proj,
            "fix-login",
            None,
            &crate::worktree::Options {
                branch: None,
                dir: Some(dir.join("worktrees")),
                cow: Some(false),
                prefix: None,
            },
        )
        .unwrap();
        let made = crate::worktree::create(&plan).unwrap();

        // 2. A copy made by hand (`git worktree add`).
        let hand = dir.join("hand-copy");
        git(&app, &["worktree", "add", "-q", "-b", "feat/hand", hand.to_str().unwrap(), "main"]);

        // Both copies resolve to `app` as their project, and carry their own copy root and branch.
        let (p1, c1) = project_of(&made.path.join("sub"), None, None).unwrap();
        assert_eq!(p1, Project { root: app.clone(), kind: Kind::Git, name: "app".to_string() });
        assert_eq!(
            c1,
            Some(Copy {
                project: app.clone(),
                root: made.path.clone(),
                branch: Some("cursio/fix-login".to_string()),
                made_by_cursio: true,
            })
        );

        let (p2, c2) = project_of(&hand, None, None).unwrap();
        assert_eq!(p2, Project { root: app.clone(), kind: Kind::Git, name: "app".to_string() });
        assert_eq!(
            c2,
            Some(Copy {
                project: app.clone(),
                root: hand.clone(),
                branch: Some("feat/hand".to_string()),
                made_by_cursio: false,
            })
        );

        // `copies_of` reads `.git/worktrees/*/gitdir` and `HEAD` directly and finds both.
        let copies = copies_of(&app);
        assert_eq!(copies.len(), 2, "{copies:?}");
        assert!(copies.contains(&c1.unwrap()));
        assert!(copies.contains(&c2.unwrap()));

        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn bare_repository_worktrees_resolve_to_one_project_and_list_their_copies() {
        let dir = folder("bare");

        // Layout A: `<project>/.bare` inside a holder folder.
        let holder = dir.join("orbit");
        let dot_bare = holder.join(".bare");
        fs::create_dir_all(&dot_bare).unwrap();
        git(&dot_bare, &["init", "-q", "--bare", "-b", "main"]);
        let seed = dir.join("seed-a");
        init_repo(&seed);
        git(&seed, &["push", "-q", dot_bare.to_str().unwrap(), "main:main"]);
        let wt1 = holder.join("main");
        let wt2 = holder.join("feat");
        git(&dot_bare, &["worktree", "add", "-q", wt1.to_str().unwrap(), "main"]);
        git(&dot_bare, &["worktree", "add", "-q", "-b", "feat", wt2.to_str().unwrap(), "main"]);

        let f1 = find(&wt1, None).unwrap();
        let f2 = find(&wt2, None).unwrap();
        assert_eq!(f1.root, holder);
        assert_eq!(f2.root, holder);
        assert_eq!(f1.copy, Some(wt1.clone()));
        assert_eq!(f2.copy, Some(wt2.clone()));
        assert_eq!(name_of(&f1.root), "orbit");
        assert_eq!(copies_of(&holder).len(), 2);

        // Layout B: standalone `<name>.git` bare repository.
        let bare_git = dir.join("engine.git");
        fs::create_dir_all(&bare_git).unwrap();
        git(&bare_git, &["init", "-q", "--bare", "-b", "main"]);
        git(&seed, &["push", "-q", bare_git.to_str().unwrap(), "main:main"]);
        let b1 = dir.join("engine-a");
        let b2 = dir.join("engine-b");
        git(&bare_git, &["worktree", "add", "-q", b1.to_str().unwrap(), "main"]);
        git(&bare_git, &["worktree", "add", "-q", "-b", "next", b2.to_str().unwrap(), "main"]);

        let fb1 = find(&b1, None).unwrap();
        let fb2 = find(&b2, None).unwrap();
        assert_eq!(fb1.root, bare_git);
        assert_eq!(fb2.root, bare_git);
        assert_eq!(name_of(&fb1.root), "engine");
        assert_eq!(fb1.copy, Some(b1));
        assert_eq!(fb2.copy, Some(b2));
        assert_eq!(copies_of(&bare_git).len(), 2);

        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_folder_with_no_git_is_a_project_when_started_in_and_stays_put_across_cd() {
        let dir = folder("nogit");
        let home = dir.join("home");
        let notes = home.join("notes");
        let sub = notes.join("daily/2026");
        let elsewhere = home.join("Downloads");
        let repo = home.join("code/app");
        fs::create_dir_all(&sub).unwrap();
        fs::create_dir_all(&elsewhere).unwrap();
        init_repo(&repo);

        // Without a starting folder, or started in `~` or `/` or a git repo, a non-git folder is no project.
        assert_eq!(find_in(&notes, None, Some(&home)), None);
        assert_eq!(find_in(&notes, Some(&home), Some(&home)), None);
        assert_eq!(find_in(&notes, Some(&disk_root()), Some(&home)), None);
        assert_eq!(find_in(&notes, Some(&repo), Some(&home)), None);
        assert_eq!(find_in(&home, Some(&home), Some(&home)), None);
        assert_eq!(find_in(&disk_root(), Some(&disk_root()), Some(&home)), None);

        // Started in `notes`, it is a `Kind::Folder` project, and `cd` into `sub` or out to `Downloads` keeps `notes`.
        let expected = Found {
            root: notes.clone(),
            branch: None,
            kind: Kind::Folder,
            copy: None,
        };
        assert_eq!(find_in(&notes, Some(&notes), Some(&home)), Some(expected.clone()));
        assert_eq!(find_in(&sub, Some(&notes), Some(&home)), Some(expected.clone()));
        assert_eq!(find_in(&elsewhere, Some(&notes), Some(&home)), Some(expected));

        let _ = fs::remove_dir_all(&dir);
    }

    /// A home folder with a folder that has no git (`Notes`, with `daily/2026` in it), one that is somewhere else (`Downloads`) and
    /// a repository (`code/app`).
    fn a_home(name: &str) -> (PathBuf, PathBuf) {
        // A folder of its own for each test: the tests run side by side, and one that takes its folder away takes the others' too.
        let dir = folder(&format!("among-{name}"));
        let home = dir.join("home");
        fs::create_dir_all(home.join("Notes/daily/2026")).unwrap();
        fs::create_dir_all(home.join("Downloads")).unwrap();
        init_repo(&home.join("code/app"));
        (dir, home)
    }

    #[test]
    fn a_folder_with_no_git_that_was_opened_is_a_project() {
        let (dir, home) = a_home("opened");
        let notes = home.join("Notes");
        // Opened (remembered), it is a project of the kind that has no git, and it is called by its folder.
        let found = find_among(&notes, std::slice::from_ref(&notes), Some(&home)).expect("an opened folder is a project");
        assert_eq!((found.root.as_path(), found.kind, found.branch.as_deref(), found.copy.as_deref()), (notes.as_path(), Kind::Folder, None, None));
        assert_eq!(found.project().name, "Notes");
        assert_eq!(kind_of(&notes), Kind::Folder);
        // Not opened, the same folder is no project at all: a folder is not one for being there.
        assert_eq!(find_among(&notes, &[], Some(&home)), None);
        // A repository is one with nothing opened, and says so by what is in it.
        let app = home.join("code/app");
        assert_eq!(find_among(&app, &[], Some(&home)).map(|found| (found.root, found.kind)), Some((app.clone(), Kind::Git)));
        assert_eq!(kind_of(&app), Kind::Git);
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_remembered_folder_is_the_project_of_what_is_inside_it_and_of_nothing_else() {
        let (dir, home) = a_home("inside");
        let notes = home.join("Notes");
        fs::create_dir_all(home.join("Notes2")).unwrap();
        let remembered = [notes.clone()];
        // Found from deeper down, and the root is the folder that was remembered, not where the shell is.
        for inside in [notes.join("daily"), notes.join("daily/2026")] {
            assert_eq!(find_among(&inside, &remembered, Some(&home)).map(|found| found.root), Some(notes.clone()), "{inside:?}");
        }
        // A folder whose name only begins the same, one beside it and the home folder are not in it.
        for outside in [home.join("Notes2"), home.join("Downloads"), home.clone()] {
            assert_eq!(find_among(&outside, &remembered, Some(&home)), None, "{outside:?}");
        }
        let _ = fs::remove_dir_all(&dir);
    }

    #[cfg(unix)]
    #[test]
    fn remembered_folders_asked_together_know_a_folder_that_is_reached_through_a_link() {
        let (dir, home) = a_home("known");
        let notes = home.join("Notes");
        let link = home.join("Shortcut");
        std::os::unix::fs::symlink(&notes, &link).unwrap();
        fs::create_dir_all(notes.join("daily")).unwrap();
        let remembered = [link.clone(), home.join("Elsewhere")];
        let known = Known::new(&remembered);
        // The folder is below the remembered one by its real path only; the one beside it and a folder that is not there are not.
        assert_eq!(known.nearest(&notes.join("daily")), Some(link.as_path()));
        assert_eq!(known.nearest(&link.join("daily")), Some(link.as_path()), "below it by its own path");
        assert_eq!(known.nearest(&home.join("Downloads")), None);
        assert_eq!(known.nearest(&home.join("Gone/deeper")), None);
        // Asked again, with the answers kept, it says the same.
        assert_eq!(known.nearest(&notes.join("daily")), Some(link.as_path()));
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn of_two_places_that_hold_a_folder_the_nearest_is_the_project() {
        let (dir, home) = a_home("nearest");
        let notes = home.join("Notes");
        let work = notes.join("work");
        fs::create_dir_all(work.join("q3")).unwrap();
        let blog = notes.join("blog");
        init_repo(&blog);
        fs::create_dir_all(blog.join("src")).unwrap();
        let root_of = |dir: &Path, remembered: &[PathBuf]| find_among(dir, remembered, Some(&home)).map(|found| (found.root, found.kind));
        // Two remembered folders, one in the other: the deeper holds what is deep in it, whichever was remembered first.
        for remembered in [vec![notes.clone(), work.clone()], vec![work.clone(), notes.clone()]] {
            assert_eq!(root_of(&work.join("q3"), &remembered), Some((work.clone(), Kind::Folder)));
            assert_eq!(root_of(&notes.join("daily"), &remembered), Some((notes.clone(), Kind::Folder)));
            // A repository inside a remembered folder is its own project, and what is in it is not the folder's.
            assert_eq!(root_of(&blog.join("src"), &remembered), Some((blog.clone(), Kind::Git)));
        }
        assert_eq!(nearest_folder(&work.join("q3"), &[notes.clone(), work.clone()]), Some(work.as_path()));
        assert_eq!(nearest_folder(&home.join("Downloads"), &[notes.clone(), work]), None);
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_remembered_folder_inside_a_repository_is_part_of_the_repository() {
        let (dir, home) = a_home("in-a-repository");
        let app = home.join("code/app");
        let docs = app.join("docs/guide");
        fs::create_dir_all(&docs).unwrap();
        // Opening a folder of a repository makes the repository the project: git is what knows what changed there.
        let found = find_among(&docs, std::slice::from_ref(&docs), Some(&home)).unwrap();
        assert_eq!((found.root, found.kind), (app, Kind::Git));
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_plain_cd_registers_nothing() {
        let (dir, home) = a_home("plain-cd");
        let (notes, downloads) = (home.join("Notes"), home.join("Downloads"));
        // Nothing was opened, so the shell going from folder to folder finds no project among folders without git...
        for visited in [&notes, &notes.join("daily/2026"), &downloads, &home] {
            assert_eq!(find_among(visited, &[], Some(&home)), None, "{visited:?}");
        }
        // ...and the one way into the list is to be put there: the shell having been in a folder does not.
        let mut recents = Recents::new(&[]);
        let _ = find_among(&notes, recents.list(), Some(&home));
        assert!(recents.list().is_empty());
        // A folder that was opened does not make its neighbour one.
        assert!(recents.touch(&notes));
        assert_eq!(find_among(&downloads, recents.list(), Some(&home)), None);
        assert_eq!(recents.list(), [notes]);
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn the_home_folder_and_the_root_of_the_disk_are_not_made_projects_by_opening_them() {
        let (dir, home) = a_home("home-and-root");
        assert_eq!(find_among(&home, std::slice::from_ref(&home), Some(&home)), None);
        assert_eq!(find_among(&home.join("Downloads"), std::slice::from_ref(&home), Some(&home)), None);
        assert_eq!(find_among(&disk_root(), &[disk_root()], Some(&home)), None);
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_folder_that_is_gone_is_dropped_without_an_error() {
        let (dir, home) = a_home("gone");
        let (notes, gone) = (home.join("Notes"), home.join("Moved"));
        fs::create_dir_all(gone.join("deep")).unwrap();
        let remembered = [gone.clone(), notes.clone()];
        let app = home.join("code/app");
        let seen = crate::disk_seen::Notes::default();
        assert_eq!(listed(&seen, &remembered, std::slice::from_ref(&app)), [gone.clone(), notes.clone(), app.clone()]);
        // The folder is moved away: it is not listed, and what the shell had in it is in no project, and nothing says why.
        let deep = gone.join("deep");
        fs::remove_dir_all(&gone).unwrap();
        assert_eq!(listed(&seen, &remembered, std::slice::from_ref(&app)), [notes.clone(), app.clone()]);
        assert_eq!(find_among(&deep, &remembered, Some(&home)), None);
        assert_eq!(find_among(&gone, &remembered, Some(&home)), None);
        // What is remembered and scanned both is listed once, and the remembered order is kept.
        assert_eq!(listed(&seen, &[app.clone(), notes.clone()], &[notes.clone(), app.clone()]), [app, notes]);
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn what_was_opened_is_kept_in_the_saved_state_and_is_a_project_after_a_restart() {
        let (dir, home) = a_home("restart");
        let (notes, app) = (home.join("Notes"), home.join("code/app"));
        let mut recents = Recents::new(&[]);
        recents.touch(&app);
        recents.touch(&notes);
        // What the window writes into `state.json` (`State::projects`) and reads from it when it starts again.
        let written = serde_json::to_string(&crate::config::State { projects: recents.list().to_vec(), ..Default::default() }).unwrap();
        let read: crate::config::State = serde_json::from_str(&written).unwrap();
        let again = Recents::new(&read.projects);
        assert_eq!(again, recents);
        assert_eq!(again.list(), [notes.clone(), app]);
        // The folder is a project in the window that read it, with nothing opened in it.
        let found = find_among(&notes.join("daily"), again.list(), Some(&home)).expect("remembered across a restart");
        assert_eq!((found.root, found.kind), (notes, Kind::Folder));
        let _ = fs::remove_dir_all(&dir);
    }

    #[cfg(unix)]
    #[test]
    fn nested_repositories_and_submodules_win_and_symlinks_or_var_paths_match() {
        let dir = folder("nested");
        let outer = dir.join("outer");
        let inner = outer.join("packages/inner");
        let sub = outer.join("vendor/sub");
        init_repo(&outer);
        init_repo(&inner);

        // A submodule has a `.git` file pointing to `../../.git/modules/sub` (not under `worktrees/`).
        fs::create_dir_all(outer.join(".git/modules/sub")).unwrap();
        fs::write(outer.join(".git/modules/sub/HEAD"), "ref: refs/heads/sub-main\n").unwrap();
        fs::create_dir_all(sub.join("src")).unwrap();
        fs::write(sub.join(".git"), "gitdir: ../../.git/modules/sub\n").unwrap();

        assert_eq!(find(&outer.join("packages"), None).unwrap().root, outer);
        assert_eq!(find(&inner.join("src"), None).unwrap().root, inner);
        let sub_found = find(&sub.join("src"), None).unwrap();
        assert_eq!(sub_found.root, sub);
        assert_eq!(sub_found.copy, None);
        assert_eq!(sub_found.branch.as_deref(), Some("sub-main"));

        // A symlink to the repository and the repository itself resolve to the same `Project.root`.
        let link = dir.join("outer-link");
        crate::os_fs::symlink(&outer, &link).unwrap();
        assert_eq!(find(&link, None).unwrap().root, outer);

        // Uncanonicalized `temp_dir` (`/var/folders/...` on macOS) and canonical (`/private/var/folders/...`) match.
        let uncanon = std::env::temp_dir()
            .join(dir.file_name().unwrap())
            .join("outer");
        assert_eq!(find(&uncanon, None).unwrap().root, outer);

        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn deleted_prunable_copy_and_copy_whose_main_folder_moved_do_not_panic_or_invent_a_project() {
        let dir = folder("broken");
        let main = dir.join("main");
        init_repo(&main);
        let keep = dir.join("keep");
        let gone = dir.join("gone");
        git(&main, &["worktree", "add", "-q", "-b", "keep", keep.to_str().unwrap(), "main"]);
        git(&main, &["worktree", "add", "-q", "-b", "gone", gone.to_str().unwrap(), "main"]);

        // Delete `gone` without pruning: `copies_of` skips the prunable entry and returns only `keep`.
        fs::remove_dir_all(&gone).unwrap();
        let copies = copies_of(&main);
        assert_eq!(copies.len(), 1);
        assert_eq!(copies[0].root, keep);
        assert_eq!(find_in(&gone, Some(&gone), None), None);

        // Move `main` away: `keep` now has a dangling `.git` file and resolves to `None` ("no project"), even if `started` is `keep`.
        let moved = dir.join("moved-main");
        fs::rename(&main, &moved).unwrap();
        assert_eq!(find(&keep, None), None);
        assert_eq!(find_in(&keep, Some(&keep), None), None);
        assert_eq!(project_of(&keep, Some(&keep), None), None);

        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn the_home_folder_is_no_project_even_with_dotfiles_in_git() {
        let dir = folder("home");
        fs::create_dir_all(dir.join(".git")).unwrap();
        fs::create_dir_all(dir.join("Downloads/x")).unwrap();
        fs::create_dir_all(dir.join("code/app/.git")).unwrap();
        fs::create_dir_all(dir.join("code/app/src")).unwrap();
        // Without being told which is home, the dotfiles are the project.
        assert_eq!(find(&dir.join("Downloads/x"), None).map(|found| found.root), Some(dir.clone()));
        // Told, they are not, for what is in no project of its own...
        assert_eq!(find(&dir.join("Downloads/x"), Some(&dir)), None);
        assert_eq!(find(&dir, Some(&dir)), None);
        // ...and what is in one stays in it.
        assert_eq!(find(&dir.join("code/app/src"), Some(&dir)).map(|found| found.root), Some(dir.join("code/app")));
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn the_root_of_the_disk_is_no_project() {
        assert_eq!(find(&disk_root(), None), None);
    }

    #[test]
    fn paths_are_said_with_the_home_folder_as_a_tilde() {
        let home = Path::new("/Users/me");
        assert_eq!(shown(Path::new("/Users/me/code/app"), Some(home)), "~/code/app");
        assert_eq!(shown(Path::new("/Users/me"), Some(home)), "~");
        assert_eq!(shown(Path::new("/opt/app"), Some(home)), "/opt/app");
        assert_eq!(shown(Path::new("/Users/me/code"), None), "/Users/me/code");
        // Not a prefix of the name, but of the folders.
        assert_eq!(shown(Path::new("/Users/meow/x"), Some(home)), "/Users/meow/x");
    }

    #[cfg(windows)]
    #[test]
    fn a_project_is_said_to_a_person_without_the_long_spelling_that_canonicalize_gives_on_windows() {
        assert_eq!(shown(Path::new(r"\\?\C:\work\app"), None), r"C:\work\app");
        assert_eq!(shown(Path::new(r"\\?\UNC\server\share\app"), None), r"\\server\share\app");
        assert_eq!(shown(Path::new(r"C:\work\app"), None), r"C:\work\app");
        // Under a home that was given in the long spelling too, the tilde still stands for it.
        assert_eq!(shown(Path::new(r"\\?\C:\Users\me\code"), Some(Path::new(r"\\?\C:\Users\me"))), shown(Path::new(r"C:\Users\me\code"), Some(Path::new(r"C:\Users\me"))));
    }

    #[test]
    fn what_is_inside_a_project_is_told_by_folders_not_by_letters() {
        assert!(contains(Path::new("/a/app"), Path::new("/a/app")));
        assert!(contains(Path::new("/a/app"), Path::new("/a/app/src")));
        assert!(!contains(Path::new("/a/app"), Path::new("/a/app2")));
        assert!(!contains(Path::new("/a/app"), Path::new("/a")));
    }

    #[test]
    fn a_folder_that_is_named_is_from_the_home_folder_or_the_root_of_the_disk() {
        let home = Path::new("/Users/me");
        assert_eq!(expand_root("~/Projects", Some(home)), Some(PathBuf::from("/Users/me/Projects")));
        assert_eq!(expand_root("  ~/code/work ", Some(home)), Some(PathBuf::from("/Users/me/code/work")));
        assert_eq!(expand_root("/srv/git", Some(home)), Some(PathBuf::from("/srv/git")));
        assert_eq!(expand_root("~/Projects", None), None, "no home folder, no folder from it");
        assert_eq!(expand_root("Projects", Some(home)), None, "a folder from where? not from here");
        assert_eq!(expand_root("~", Some(home)), None, "the home folder itself is not one to look through");
        assert_eq!(expand_root("", Some(home)), None);
    }

    #[test]
    fn the_projects_of_a_folder_are_its_folders_that_have_a_git_and_are_found_by_name() {
        let dir = folder("scan");
        // Two steps down is still found; three is not.
        for project in ["Zeta", "alpha", "work/deep", "work/deeper/too-deep", "outer/inner"] {
            fs::create_dir_all(dir.join(project).join(".git")).unwrap();
        }
        // A worktree has a file in place of the folder: it is a copy, not a project of its own.
        fs::create_dir_all(dir.join("side")).unwrap();
        fs::write(dir.join("side/.git"), "gitdir: /elsewhere\n").unwrap();
        fs::create_dir_all(dir.join("alpha-worktrees/fix-bug")).unwrap();
        fs::write(dir.join("alpha-worktrees/fix-bug/.git"), format!("gitdir: {}\n", dir.join("alpha/.git/worktrees/fix-bug").display())).unwrap();
        // What is not one, what a build leaves, what is hidden, and what is inside a project.
        fs::create_dir_all(dir.join("plain/notes")).unwrap();
        fs::create_dir_all(dir.join("node_modules/pkg/.git")).unwrap();
        fs::create_dir_all(dir.join(".hidden/proj/.git")).unwrap();
        fs::create_dir_all(dir.join("alpha/vendor/lib/.git")).unwrap();
        fs::create_dir_all(dir.join("alpha/sub/.git")).unwrap();
        let found = scan(std::slice::from_ref(&dir), None);
        // Said with `/` between the folders, as the names of the test are written (a Windows path has `\`).
        let names: Vec<String> = found.iter().map(|root| crate::testkit::spelled_as_unix(&root.strip_prefix(&dir).unwrap().display().to_string())).collect();
        assert_eq!(names, ["alpha", "work/deep", "outer/inner", "Zeta"], "{names:?}");
        // A root that is a project is one, once, however it is named twice.
        let again = scan(&[dir.join("alpha"), dir.join("alpha")], None);
        assert_eq!(again, [dir.join("alpha")]);
        // The home folder is none, though its dotfiles are in git.
        fs::create_dir_all(dir.join(".git")).unwrap();
        let with_home = scan(std::slice::from_ref(&dir), Some(&dir));
        assert!(!with_home.contains(&dir), "{with_home:?}");
        assert!(with_home.contains(&dir.join("alpha")));
        // A folder that is not there is no trouble.
        assert!(scan(&[dir.join("nowhere")], None).is_empty());
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn the_projects_of_a_folder_are_found_by_name_as_a_dictionary_has_the_names() {
        // His A1152g: `Ёж` stands beside `еж`, between `ан` and `ела`, and not after `Яр`.
        let dir = folder("scan-yo");
        for project in ["\u{42f}\u{440}", "\u{401}\u{436}", "\u{435}\u{43b}\u{430}", "\u{430}\u{43d}"] {
            fs::create_dir_all(dir.join(project).join(".git")).unwrap();
        }
        let names: Vec<String> = scan(std::slice::from_ref(&dir), None).iter().map(|root| crate::fold::form(&name_of(root)).into_owned()).collect();
        assert_eq!(names, ["\u{430}\u{43d}", "\u{401}\u{436}", "\u{435}\u{43b}\u{430}", "\u{42f}\u{440}"], "{names:?}");
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn the_folders_that_are_offered_are_the_usual_ones_that_exist_and_are_not_named() {
        let home = folder("usual");
        fs::create_dir_all(home.join("Projects")).unwrap();
        fs::create_dir_all(home.join("code")).unwrap();
        fs::create_dir_all(home.join("Documents/GitHub")).unwrap();
        fs::write(home.join("src"), "a file is not a folder").unwrap();
        assert_eq!(usual_roots(&home, &[]), [home.join("Projects"), home.join("code")]);
        assert_eq!(usual_roots(&home, &[home.join("Projects")]), [home.join("code")]);
        // What macOS asks to be allowed into is never offered.
        assert!(usual_roots(&home, &[]).iter().all(|folder| !folder.starts_with(home.join("Documents"))));
        let _ = fs::remove_dir_all(&home);
    }

    /// b2732: a folder that is named in another spelling is named where the system reads the two as one (`os_fs::same_place`: on Windows the slash and the capitals are no difference).
    #[test]
    fn a_usual_folder_that_is_named_in_another_spelling_is_named_on_windows_and_is_not_on_a_mac() {
        let home = folder("usual-spelling");
        fs::create_dir_all(home.join("Projects")).unwrap();
        let spelled = PathBuf::from(home.join("Projects").to_string_lossy().to_uppercase().replace('\\', "/"));
        assert_eq!(usual_roots(&home, &[spelled]).is_empty(), cfg!(windows), "`Projects` named as in capitals with slashes");
        let ended = PathBuf::from(format!("{}{}", home.join("Projects").to_string_lossy(), std::path::MAIN_SEPARATOR));
        assert!(usual_roots(&home, &[ended]).is_empty(), "a separator at the end is no difference anywhere");
        let _ = fs::remove_dir_all(&home);
    }

    fn paths(recents: &Recents) -> Vec<&str> {
        recents.list().iter().map(|path| path.to_str().unwrap()).collect()
    }

    #[test]
    fn the_project_worked_in_last_is_first_and_each_is_there_once() {
        let mut recents = Recents::new(&[PathBuf::from("/a"), PathBuf::from("/b"), PathBuf::from("/a")]);
        assert_eq!(paths(&recents), ["/a", "/b"]);
        assert!(recents.touch(Path::new("/b")));
        assert_eq!(paths(&recents), ["/b", "/a"]);
        assert!(!recents.touch(Path::new("/b")), "already the latest: nothing changed");
        assert!(recents.touch(Path::new("/c")));
        assert_eq!(paths(&recents), ["/c", "/b", "/a"]);
    }

    #[test]
    fn a_project_that_is_only_known_goes_behind_and_is_not_added_twice() {
        let mut recents = Recents::new(&[PathBuf::from("/a")]);
        assert!(recents.know(Path::new("/b")));
        assert!(!recents.know(Path::new("/b")));
        assert!(!recents.know(Path::new("/a")));
        assert_eq!(paths(&recents), ["/a", "/b"]);
    }

    #[test]
    fn no_more_are_kept_than_there_is_room_for_and_the_oldest_go_first() {
        let many: Vec<PathBuf> = (0..MOST + 5).map(|number| PathBuf::from(format!("/p{number}"))).collect();
        let mut recents = Recents::new(&many);
        assert_eq!(recents.list().len(), MOST);
        assert!(!recents.know(Path::new("/extra")), "no room to know one more");
        assert!(recents.touch(Path::new("/extra")));
        assert_eq!(recents.list().len(), MOST);
        assert_eq!(recents.list()[0], PathBuf::from("/extra"));
        assert_eq!(recents.list()[MOST - 1], PathBuf::from(format!("/p{}", MOST - 2)));
    }

    #[test]
    fn a_project_that_is_gone_is_let_go() {
        let mut recents = Recents::new(&[PathBuf::from("/a"), PathBuf::from("/b")]);
        assert!(recents.forget(Path::new("/a")));
        assert!(!recents.forget(Path::new("/a")));
        assert_eq!(paths(&recents), ["/b"]);
    }

    #[test]
    fn the_files_root_follows_remembered_folders_as_well_as_repositories_and_worktrees() {
        let dir = folder("files-root");
        let home = dir.join("home");
        fs::create_dir_all(home.join(".git")).unwrap();
        fs::create_dir_all(home.join("Downloads")).unwrap();
        let repo = dir.join("repo");
        fs::create_dir_all(repo.join(".git")).unwrap();
        fs::create_dir_all(repo.join("src/deep")).unwrap();
        let notes = dir.join("notes");
        fs::create_dir_all(notes.join("daily/oct")).unwrap();
        let stray = dir.join("stray/sub");
        fs::create_dir_all(&stray).unwrap();

        let remembered = [notes.clone()];
        assert_eq!(files_root_of(&repo.join("src/deep"), &remembered, Some(&home)), repo);
        assert_eq!(files_root_of(&notes.join("daily/oct"), &remembered, Some(&home)), notes);
        assert_eq!(files_root_of(&stray, &remembered, Some(&home)), stray);
        assert_eq!(files_root_of(&home.join("Downloads"), &remembered, Some(&home)), home.join("Downloads"));

        let _ = fs::remove_dir_all(&dir);
    }
}

#[cfg(test)]
mod windows_paths_tests;

#[cfg(test)]
mod folder_check_tests;

#[cfg(test)]
mod text_folding_tests;

#[cfg(all(test, feature = "gui"))]
mod shown_stuck_tests;

#[cfg(test)]
mod listed_stuck_tests;

#[cfg(test)]
mod find_in_time_tests;

#[cfg(test)]
mod find_each_tests;

// What the list of Sessions keeps of `copy_name_in` for its rows (b3763). The window tests of that list use its project, its copies that a Task makes and takes away.
#[cfg(any(test, test_support))]
pub mod copy_names_tests;

#[cfg(test)]
mod copy_names_stuck_tests;

// What the list of copy names follows of the disk for the roots of the copies: once for the list, and not once for each folder that is held against them.
#[cfg(test)]
mod copy_names_roots_tests;

// What the disk says of where the roots of the list of projects really are, so that `listed` has one line for one folder.
mod one_place;

#[cfg(test)]
mod one_line_tests;

// The path of a project as it is said and taken back, whatever its drive, share, letters and length (Windows).
#[cfg(test)]
mod path_forms_tests;

// What the label of a project asks of the disk, counted: a folder of this computer once, a share or a device of Windows not at all.
#[cfg(test)]
mod shown_probe_tests;

// What to say beside the name of a project that another project of the list is called as well.
mod apart;
// The lists of the window name projects with these; the plain build has no window, and so no one that takes them.
#[allow(unused_imports)]
pub use apart::{Named, tell_apart, told_by, with_place};
