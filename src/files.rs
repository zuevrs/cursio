//! The files of a folder, as a tree to look at and take a name from.
//!
//! It is not an editor, and not a file manager: it is the project beside the
//! panes, so that the name of a file can be put on the line of an agent with
//! one click instead of being typed. A folder is read when it is opened, and
//! again now and then while it is looked at; what the `.gitignore` of the
//! project leaves out (`target`, `node_modules`) is not listed, as `git` would
//! not list it (unless the key `show_ignored_files` says to).

use crate::disk::{self, Change, Changes, Listing};
pub use crate::disk::{Entry, Mark, branch_of, index, root_of};
use std::collections::{BTreeSet, HashMap};
use std::path::{Path, PathBuf};

/// How long the thread that draws the window waits for a folder that it reads: a blink. A folder that is slower than that is left unread for now, and the window's own reading of the open folders, which is out of its
/// way, fills it in when it has come. A test waits longer: a thread that is late on a busy machine is no folder that does not answer.
#[cfg(all(feature = "gui", not(test)))]
const READ_WITHIN: std::time::Duration = std::time::Duration::from_millis(100);
#[cfg(all(feature = "gui", test))]
const READ_WITHIN: std::time::Duration = std::time::Duration::from_secs(5);

/// Asks the disk of a folder for the tree, which is done on the thread that draws the window: where there is a window it is asked on a thread of its own and waited for a blink (`stuck_disk`), so that a folder on a mount
/// that never answers holds no window, and a folder that has not answered is not asked again while the first question is out; where there is none (a computer that only answers for a window on another one)
/// it is asked as it always was. None when the folder did not answer in time.
fn ask<T: Send + 'static>(dir: &Path, read: impl FnOnce() -> T + Send + 'static) -> Option<T> {
    #[cfg(feature = "gui")]
    {
        crate::stuck_disk::within(dir, READ_WITHIN, read)
    }
    #[cfg(not(feature = "gui"))]
    {
        let _ = dir;
        Some(read())
    }
}

/// Whether `path` is a folder, when the disk says so in time (`ask`): none for one that did not answer, which is not known to be gone.
fn is_folder(path: &Path) -> Option<bool> {
    let asked = path.to_path_buf();
    ask(path, move || asked.is_dir())
}

/// A line of the tree as it is shown.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Row {
    /// A file or a folder, how deep in the tree it is, and whether the folder is open.
    Item { entry: Entry, depth: usize, open: bool },
    /// What a folder has more than is listed, under the last of what is.
    More { count: usize, depth: usize },
    /// A folder that is open on another computer, and has not been heard from yet.
    Waiting { depth: usize },
    /// A folder that is open and could not be opened (`disk::Listing::shut`), and why: it is not empty, it is not known what it holds.
    Shut { depth: usize, why: std::io::ErrorKind },
}

/// The files under a folder, the folders that are open, and what was last
/// found in each of them.
pub struct Tree {
    root: PathBuf,
    /// The branch the project is on, when it is a clone.
    branch: Option<String>,
    open: BTreeSet<PathBuf>,
    /// Passive pane updates must respect the folders the user closed.
    folded_by_user: BTreeSet<PathBuf>,
    listings: HashMap<PathBuf, Listing>,
    /// The files are on another computer. Nothing is read here: what the
    /// folders that are open have is asked of it (`wanted`) and put in as it
    /// comes (`fill`), out of the way of the window.
    far: bool,
    /// What git says has changed in the project, as it was last asked.
    changes: Changes,
    /// The last time git was asked what has changed it could not say (it could not be started, or the other computer did not answer): `changes` is then what was known before, and an
    /// empty list of it is not git's word that nothing has changed.
    changes_failed: bool,
    /// What the ignore files leave out is listed too (the key `show_ignored_files`), in what is read here from now on.
    show_ignored: bool,
    /// Bumped whenever the open folders, their listings, the branch, or git changes are updated.
    version: u64,
    /// The folders that were opened for the chain of a folder (`follow_chain`) since the window last asked: they need listing, and the window does it out of its own way.
    opened: Vec<PathBuf>,
}

/// How many folders one line of the tree may stand for (`a/b/c`): a chain of folders cut short is only drawn longer, and a loop of links is never followed far.
const CHAIN_MOST: usize = 24;

/// The names that `path` has below `root`, when it is in it: by their words as the system tells them apart (a Windows disk does not tell `App` from `app`), with the `.` and `..` of the
/// path read out, so that one that climbs out of the root is no folder of it whatever it begins with (`root/..` is the folder above). None where it is not in the root.
fn names_below(root: &Path, path: &Path) -> Option<Vec<std::ffi::OsString>> {
    use std::path::Component;
    let plain = crate::sessions::collapsed(path)?;
    if !crate::os_fs::is_within(&plain, root) {
        return None;
    }
    let names = plain.components().skip(root.components().count()).filter_map(|part| match part {
        Component::Normal(name) => Some(name.to_os_string()),
        _ => None,
    });
    Some(names.collect())
}

impl Tree {
    /// The files of a project, its first level open, with what the ignore files leave out left out.
    #[cfg(test)]
    pub fn new(root: PathBuf) -> Tree {
        Tree::new_with(root, false)
    }

    /// The files of a project, its first level open, with what the ignore files leave out listed too when `show_ignored` says so.
    pub fn new_with(root: PathBuf, show_ignored: bool) -> Tree {
        // A folder that does not answer in a blink has no branch and no listing for now (`ask`): its first line says it is waited for, and the window's own reading of the open folders brings both when it has answered.
        let branch_root = root.clone();
        let mut tree = Tree {
            branch: ask(&root, move || branch_of(&branch_root)).flatten(),
            open: BTreeSet::new(),
            folded_by_user: BTreeSet::new(),
            listings: HashMap::new(),
            root,
            far: false,
            changes: Changes::default(),
            changes_failed: false,
            show_ignored,
            version: 1,
            opened: Vec::new(),
        };
        tree.open.insert(tree.root.clone());
        tree.read(&tree.root.clone());
        tree
    }

    /// Whether what the ignore files leave out is listed.
    pub fn show_ignored(&self) -> bool {
        self.show_ignored
    }

    /// Lists what the ignore files leave out, or stops. Whether that is a change: the folders that are open are read again by the next `refresh`
    /// (or by the window's own reading of them), and not here.
    pub fn set_show_ignored(&mut self, show: bool) -> bool {
        std::mem::replace(&mut self.show_ignored, show) != show
    }

    /// The files of a project on another computer, its first level open and
    /// nothing in it yet.
    pub fn far(root: PathBuf) -> Tree {
        let mut open = BTreeSet::new();
        open.insert(root.clone());
        Tree { root, branch: None, open, folded_by_user: BTreeSet::new(), listings: HashMap::new(), far: true, changes: Changes::default(), changes_failed: false, show_ignored: false, version: 1, opened: Vec::new() }
    }

    /// Monotonic revision counter bumped whenever the tree's open folders, listings, branch, or changes are modified.
    pub fn revision(&self) -> u64 {
        self.version
    }

    fn bump(&mut self) {
        self.version = self.version.wrapping_add(1).max(1);
    }

    pub fn root(&self) -> &Path {
        &self.root
    }

    /// What keeps the folder of the tree from being read at all, if anything does: it is not there any more (`NotFound`), or the system will not open it (a folder of a
    /// disk that asked for a permission and was refused). None for a folder that is read, and for the files of another computer, which are not read here.
    pub fn root_shut(&self) -> Option<std::io::ErrorKind> {
        if self.far {
            return None;
        }
        self.listings.get(&self.root)?.shut
    }

    pub fn branch(&self) -> Option<&str> {
        self.branch.as_deref()
    }

    /// The files in the folders that have been read so far, by their paths from the root, in order: what there is to look
    /// through for a file before the whole of the project has been read (or, on another computer, has come). What the ignore files
    /// leave out is not among them, listed in the tree or not: a search for a file is not to find build output.
    pub fn known_files(&self) -> Vec<String> {
        let mut known: Vec<String> = self
            .listings
            .values()
            .flat_map(|listing| listing.entries.iter())
            .filter(|entry| !entry.dir && !entry.ignored)
            .filter_map(|entry| entry.path.strip_prefix(&self.root).ok())
            .map(crate::os_fs::git_name)
            .collect();
        known.sort();
        known
    }

    /// Which line of the tree a path is on, when it is shown: a folder that is in the middle of a chain is on the line of the chain (`a` and `a/b` are on the line `a/b/c`).
    pub fn line_of(&self, path: &Path) -> Option<usize> {
        let shown = self.shown_as(path);
        self.rows().iter().position(|row| matches!(row, Row::Item { entry, .. } if crate::far_path::same(&entry.path, &shown)))
    }

    /// The path that names the line of the tree a path is on: the last folder of the chain that `path` is in (the folders of a chain are
    /// one line, `a/b/c`, and it is the last of them that the line opens and shuts), or the path itself when it is no part of a chain.
    pub fn shown_as(&self, path: &Path) -> PathBuf {
        let mut at = path;
        for _ in 0..CHAIN_MOST {
            match self.sole_folder(at) {
                Some(next) => at = &next.path,
                None => break,
            }
        }
        at.to_path_buf()
    }

    /// The folder that a folder holds alone: its listing is known, whole, and has one folder in it and nothing else. A link to a folder is never one: it is a line of its own, with
    /// the arrow and its target, and a chain that went through it would hide where it leads (and open it by itself, to wherever that is).
    fn sole_folder(&self, dir: &Path) -> Option<&Entry> {
        let listing = self.listings.get(dir)?;
        match listing.entries.as_slice() {
            [only] if only.dir && !only.link && listing.more == 0 => Some(only),
            _ => None,
        }
    }

    /// A line of a folder is the line of the chain that it begins (a folder with one folder in it, and that with one, and so on): the last
    /// of them, under the names of all, `a/b/c`. What is not a folder, or holds more than a folder, is as it is.
    fn compacted(&self, entry: &Entry) -> Entry {
        let mut shown = entry.clone();
        if !shown.dir {
            return shown;
        }
        for _ in 0..CHAIN_MOST {
            let Some(next) = self.sole_folder(&shown.path) else { break };
            shown = Entry { path: next.path.clone(), name: format!("{}/{}", shown.name, next.name), dir: true, link: next.link, target: next.target.clone(), ignored: next.ignored };
        }
        shown
    }

    /// A folder was read for the first time and is open: when it has one folder in it that folder is opened as well, and so on down, so that
    /// opening `a` lands on what is in `a/b/c` and not on a line that has to be opened again. A folder that was read before is left as
    /// the person left it, so that shutting the line of a chain is not undone by the next reading. With `read_now` the folders opened
    /// are read here (the tree is on this disk and the folders are known to be small: each is the only thing in its folder); without
    /// it they are said to the window by `take_opened`, which has them listed out of the way.
    fn follow_chain(&mut self, dir: &Path, read_now: bool) {
        // The root is open as the first level of the project, not because a person opened it: a root that holds one folder shows that folder shut, as it always did, and a chain begins at a folder
        // that was opened.
        if dir == self.root.as_path() {
            return;
        }
        let mut at = dir.to_path_buf();
        for _ in 0..CHAIN_MOST {
            if !self.open.contains(&at) {
                break;
            }
            let Some(next) = self.sole_folder(&at).map(|entry| entry.path.clone()) else { break };
            if self.listings.contains_key(&next) || self.folded_by_user.contains(&next) {
                break;
            }
            self.open.insert(next.clone());
            // A folder that did not answer in a blink is one for the window to list out of its own way, as one that was not to be read here.
            let listed = read_now && !self.far && {
                let (shown, asked) = (self.show_ignored, next.clone());
                ask(&next, move || disk::list_with(&asked, shown)).map(|listing| self.listings.insert(next.clone(), listing)).is_some()
            };
            if !listed {
                self.opened.push(next.clone());
            }
            at = next;
        }
    }

    /// The folders that were opened for a chain since this was last asked, and not listed: the window has them listed.
    pub fn take_opened(&mut self) -> Vec<PathBuf> {
        std::mem::take(&mut self.opened)
    }

    /// Whether a folder is open.
    pub fn is_open(&self, dir: &Path) -> bool {
        self.open.contains(dir)
    }

    /// Shuts every folder but the root, and keeps what each had: one that is opened again is there at once, and read again. Whether any was open.
    pub fn collapse_all(&mut self) -> bool {
        let before = self.open.len();
        let root = self.root.clone();
        self.folded_by_user.extend(self.open.iter().filter(|dir| **dir != root).cloned());
        self.open.retain(|dir| *dir == root);
        let changed = self.open.len() != before;
        if changed {
            self.bump();
        }
        changed
    }

    /// Opens a folder, or closes it if it is open.
    #[cfg(test)]
    pub fn toggle(&mut self, dir: &Path) {
        if self.open.remove(dir) {
            self.folded_by_user.insert(dir.to_path_buf());
            self.bump();
            return;
        }
        self.folded_by_user.remove(dir);
        self.open.insert(dir.to_path_buf());
        self.open_chain_above(dir);
        self.read(dir);
        self.bump();
    }

    /// Opens or closes a folder without listing it on the UI thread; returns `true` when the folder was opened and needs listing.
    pub fn toggle_deferred(&mut self, dir: &Path) -> bool {
        if self.open.remove(dir) {
            self.folded_by_user.insert(dir.to_path_buf());
            self.bump();
            return false;
        }
        self.folded_by_user.remove(dir);
        self.open.insert(dir.to_path_buf());
        self.open_chain_above(dir);
        self.bump();
        !self.far
    }

    /// A line of a chain that is opened opens the folders before it in the chain too (`a` and `a/b` before `a/b/c`): they are what is read again while the tree is looked at,
    /// and a second thing that comes into one of them would otherwise never end the chain on the screen.
    fn open_chain_above(&mut self, dir: &Path) {
        let mut at = dir.to_path_buf();
        for _ in 0..CHAIN_MOST {
            let Some(parent) = at.parent().map(Path::to_path_buf) else { break };
            if parent == self.root || !self.sole_folder(&parent).is_some_and(|only| only.path == at) {
                break;
            }
            self.open.insert(parent.clone());
            at = parent;
        }
    }

    /// Follow the current directory unless that would undo an explicit fold.
    pub(crate) fn follow_directory(&mut self, path: &Path) {
        if !self.folded_by_user.iter().any(|dir| path.starts_with(dir)) {
            self.reveal(path);
        }
    }

    /// Opens every folder from the root down to a path, so that it is seen.
    pub fn reveal(&mut self, path: &Path) {
        self.folded_by_user.retain(|dir| !path.starts_with(dir));
        // On a computer of another kind than this window's own the folders down to the path are told as that computer writes them (`far_path`).
        if self.far
            && let Some(folders) = crate::far_path::folders_down(&self.root, path)
        {
            let mut changed = false;
            for dir in folders {
                changed |= self.open.insert(dir);
            }
            if changed {
                self.bump();
            }
            return;
        }
        let Some(inside) = names_below(&self.root, path) else { return };
        let mut at = self.root.clone();
        let mut changed = false;
        let mut answered = true;
        for name in inside {
            if !self.open.contains(&at) {
                self.open.insert(at.clone());
                answered = self.read(&at.clone());
                changed = true;
            }
            at = self.spelled_in(&at, &name);
            // A folder that did not answer holds the ones below it: they are not asked, and are opened by the window's reading when it has answered.
            if !answered {
                break;
            }
        }
        // The folder the path is, when it is one (what is on another computer is told by the pane being there).
        if answered && at != self.root && !self.open.contains(&at) && (self.far || is_folder(&at).unwrap_or(false)) {
            self.open.insert(at.clone());
            self.read(&at);
            changed = true;
        }
        if changed {
            self.bump();
        }
    }

    /// The path of `name` in the folder `dir`, as the listing of the folder spells it where it has one: a Windows disk tells a folder under any letters, but a folder is open under the
    /// spelling that its listing gives it (`rows` look for it so), so a path in other letters than the disk's has to be put in the disk's.
    fn spelled_in(&self, dir: &Path, name: &std::ffi::OsStr) -> PathBuf {
        let plain = dir.join(name);
        if !cfg!(windows) {
            return plain;
        }
        let listed = self.listings.get(dir).and_then(|listing| listing.entries.iter().find(|entry| crate::os_fs::same_place(&entry.path, &plain)));
        listed.map_or(plain, |entry| entry.path.clone())
    }

    /// Reads the open folders again. Whether anything changed is the answer.
    /// What is on another computer is not read here.
    pub fn refresh(&mut self) -> bool {
        if self.far {
            return false;
        }
        let mut changed = false;
        // What did not answer in a blink (`ask`) is left as it was, the folders after it too: this is the thread that draws the window, and the window's own reading of the open folders is out of its way.
        let branch_root = self.root.clone();
        if let Some(branch) = ask(&self.root, move || branch_of(&branch_root))
            && branch != self.branch
        {
            self.branch = branch;
            changed = true;
        }
        let open: Vec<PathBuf> = self.open.iter().cloned().collect();
        for dir in open {
            let (shown, asked) = (self.show_ignored, dir.clone());
            let Some(now) = ask(&dir, move || disk::list_with(&asked, shown)) else { break };
            if self.listings.get(&dir) != Some(&now) {
                self.listings.insert(dir, now);
                changed = true;
            }
        }
        // A folder that went away is not open any more, the one of the project aside: it stays open and says that it is gone (`root_shut`); one that did not answer is not known to have.
        let before = self.open.len();
        let root = self.root.clone();
        self.open.retain(|dir| *dir == root || is_folder(dir).unwrap_or(true));
        let any_changed = changed || self.open.len() != before;
        if any_changed {
            self.bump();
        }
        any_changed
    }

    /// Removes open folders that are no longer directories on disk; returns `true` when any folder was removed.
    pub fn retain_existing_open_dirs(&mut self, removed: &[PathBuf]) -> bool {
        if self.far || removed.is_empty() {
            return false;
        }
        let mut changed = false;
        for dir in removed {
            if *dir == self.root {
                // The folder of the project itself is gone. It stays open with a listing that says so (`root_shut`): a tree that let it go would draw an empty folder,
                // and would not read it again when it is back (a disk that was pulled out and put in).
                let gone = Listing { entries: Vec::new(), more: 0, shut: Some(std::io::ErrorKind::NotFound) };
                if self.listings.get(dir) != Some(&gone) {
                    self.listings.insert(dir.clone(), gone);
                    changed = true;
                }
            } else if self.open.remove(dir) {
                self.listings.remove(dir);
                changed = true;
            }
        }
        if changed {
            self.bump();
        }
        changed
    }

    /// The folders that are open: what the other computer is asked for, again
    /// and again, to have them as they are.
    pub fn wanted(&self) -> Vec<PathBuf> {
        self.open.iter().cloned().collect()
    }

    /// What the other computer said a folder has. Whether that is news is the
    /// answer; a folder that was closed since it was asked for is left out.
    pub fn fill(&mut self, dir: &Path, listing: Listing) -> bool {
        if !self.open.contains(dir) || self.listings.get(dir) == Some(&listing) {
            return false;
        }
        let first = !self.listings.contains_key(dir);
        self.listings.insert(dir.to_path_buf(), listing);
        if first {
            self.follow_chain(dir, false);
        }
        self.bump();
        true
    }

    /// The branch, as the other computer said it. Whether that is news.
    pub fn set_branch(&mut self, branch: Option<String>) -> bool {
        if self.branch == branch {
            return false;
        }
        self.branch = branch;
        self.bump();
        true
    }

    /// What git said has changed in the project. Whether that is news.
    pub fn set_changes(&mut self, list: Vec<Change>) -> bool {
        self.changes_failed = false;
        let now = Changes::new(list);
        if now == self.changes {
            return false;
        }
        self.changes = now;
        self.bump();
        true
    }

    /// Git could not say what has changed (`changes_failed`): what is kept is what was known. Whether that is news.
    pub fn fail_changes(&mut self) -> bool {
        !std::mem::replace(&mut self.changes_failed, true)
    }

    /// Whether the last asking of git what has changed ended in a failure to say: the list of changes may be empty and is no sign that nothing has changed.
    pub fn changes_failed(&self) -> bool {
        self.changes_failed
    }

    /// The files that have changed, as git said, in the order of the paths.
    pub fn changes(&self) -> &[Change] {
        self.changes.list()
    }

    /// How many files have changed.
    pub fn changed(&self) -> usize {
        self.changes.len()
    }

    /// Whether that count is a lower bound: the list of changes was cut at the most that is kept (`disk::is_cut`), so a count of it is
    /// written with `diff::at_least`.
    pub fn changes_cut(&self) -> bool {
        crate::disk::is_cut(self.changed())
    }

    /// Whether any file has.
    pub fn has_changes(&self) -> bool {
        !self.changes.is_empty()
    }

    /// A path from the root, as it is told to git.
    fn told_to_git(&self, path: &Path) -> Option<String> {
        let inside = crate::os_fs::git_name(path.strip_prefix(&self.root).ok()?);
        (!inside.is_empty()).then_some(inside)
    }

    /// How a file stands with git, when it is not as it was committed; for a
    /// folder, when all of it is new.
    pub fn mark_of(&self, path: &Path) -> Option<Mark> {
        self.changes.mark_of(&self.told_to_git(path)?)
    }

    /// How many files that have changed are in a folder.
    pub fn changed_under(&self, path: &Path) -> usize {
        self.told_to_git(path).map_or(0, |inside| self.changes.under(&inside))
    }

    /// The files that have changed, each by its path from the root, in the
    /// order of the paths: a list to look at instead of the tree.
    pub fn changed_rows(&self) -> Vec<Row> {
        self.changes
            .list()
            .iter()
            .map(|change| Row::Item {
                // As git says it, put in the root as the computer of the project writes it (`far_path`).
                entry: Entry {
                    path: crate::far_path::join_git(&self.root, change.path.trim_end_matches('/')),
                    name: change.path.clone(),
                    dir: false,
                    // Git's list says nothing of what a path is on the disk: only the tree of the files marks a link.
                    link: false,
                    target: None,
                    // A file that git says has changed is not one that the ignore files leave out.
                    ignored: false,
                },
                depth: 0,
                open: false,
            })
            .collect()
    }

    /// A folder that is open and is not known yet.
    pub fn is_waiting(&self) -> bool {
        self.open.iter().any(|dir| !self.listings.contains_key(dir))
    }

    /// Reads a folder into the tree. False when the folder did not answer in a blink (`ask`): it stays open and unread, the line of the tree says that it is waited for, and the window's reading of the open folders
    /// lists it when it has come back.
    fn read(&mut self, dir: &Path) -> bool {
        if self.far {
            return true;
        }
        let first = !self.listings.contains_key(dir);
        let (shown, asked) = (self.show_ignored, dir.to_path_buf());
        let Some(listing) = ask(dir, move || disk::list_with(&asked, shown)) else { return false };
        self.listings.insert(dir.to_path_buf(), listing);
        if first {
            self.follow_chain(dir, true);
        }
        true
    }

    /// The lines of the tree, from the top: a folder, and what is in it when it is open.
    pub fn rows(&self) -> Vec<Row> {
        let mut rows = Vec::new();
        self.add_rows(&self.root, 0, &mut rows);
        rows
    }

    fn add_rows(&self, dir: &Path, depth: usize, rows: &mut Vec<Row>) {
        let Some(listing) = self.listings.get(dir) else {
            if self.open.contains(dir) {
                rows.push(Row::Waiting { depth });
            }
            return;
        };
        for entry in &listing.entries {
            let entry = self.compacted(entry);
            let open = entry.dir && self.open.contains(&entry.path);
            rows.push(Row::Item { entry: entry.clone(), depth, open });
            if open {
                self.add_rows(&entry.path, depth + 1, rows);
            }
        }
        if let (Some(why), true) = (listing.shut, depth > 0) {
            rows.push(Row::Shut { depth, why });
        }
        if listing.more > 0 {
            rows.push(Row::More { count: listing.more, depth });
        }
    }
}

pub(crate) use crate::file_find::*;

/// A program that opens a file to be worked on, as an app of the Mac.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Editor {
    /// What the menu calls it.
    pub name: &'static str,
    /// The name of the app, as `open -a` takes it.
    pub app: &'static str,
}

/// An editor whose name in the menu is also the name of its app: one text, not two that could drift apart.
const fn same(name: &'static str) -> Editor {
    Editor { name, app: name }
}

const EDITORS: [Editor; 11] = [
    Editor { name: "Cursor", app: "Cursor" },
    Editor { name: "VS Code", app: "Visual Studio Code" },
    Editor { name: "Zed", app: "Zed" },
    same(tr_const!("VSCodium")),
    same(tr_const!("Trae")),
    same(tr_const!("Positron")),
    same(tr_const!("Void")),
    Editor { name: "Sublime Text", app: "Sublime Text" },
    same(tr_const!("Lapce")),
    same(tr_const!("BBEdit")),
    same(tr_const!("TextMate")),
];

/// Those of the editors that are among the apps in these folders.
pub fn editors_in(apps: &[PathBuf]) -> Vec<Editor> {
    EDITORS.iter().filter(|editor| apps.iter().any(|dir| dir.join(format!("{}.app", editor.app)).is_dir())).copied().collect()
}

/// `editors_in`, where each folder of apps is asked of the disk on a thread of its own and waited for a blink (`ask`): none where a folder did not answer.
fn editors_asked(apps: &[PathBuf]) -> Option<Vec<Editor>> {
    let mut found: Vec<Editor> = Vec::new();
    for dir in apps {
        let asked = dir.clone();
        found.extend(ask(dir, move || editors_in(std::slice::from_ref(&asked)))?);
    }
    Some(EDITORS.iter().filter(|editor| found.contains(editor)).copied().collect())
}

/// The editors this Mac has, looked for once. The menu of a file asks it, on the thread that draws the window, so the folders of apps are asked of the disk with a blink to answer (`editors_asked`): where one does
/// not, no editor is offered for now, nothing is kept of it, and the next menu asks again.
pub fn editors() -> &'static [Editor] {
    static FOUND: std::sync::OnceLock<Vec<Editor>> = std::sync::OnceLock::new();
    if let Some(found) = FOUND.get() {
        return found;
    }
    let mut apps = vec![PathBuf::from("/Applications")];
    if let Some(home) = crate::os_paths::home_var() {
        apps.push(PathBuf::from(home).join("Applications"));
    }
    match editors_asked(&apps) {
        Some(found) => FOUND.get_or_init(|| found),
        None => &[],
    }
}

/// What `open` is asked to do with a path.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Open {
    /// A file is shown in Finder, selected; a folder is opened there, except a folder that runs when the Mac opens it (an app, a workflow),
    /// which is shown as a file is (`runs_when_opened`). On Windows, Explorer does the same with its own words: a file is selected in its folder and a folder is opened.
    Show,
    /// With the app the Mac has for it, except a file that runs when the Mac opens it, which is opened as `Text` (`runs_when_opened`).
    Default,
    /// With the editor the Mac has for text, whatever else claims the file's own kind (`open -t`): what the settings' own `Open config
    /// file` does, and what the sheet of an agent's settings does for the agent's file.
    Text,
    /// With an app that is named. The app is the person's choice (the `editor` of the config, or one of `editors()`): the file is a document
    /// of that app, and a person who names a program that runs files has said that it is to run them.
    With(&'static str),
}

/// The kinds of file that RUN when the Mac opens them as a double click would: a script for the Terminal (`command`, `tool`, `terminal`),
/// an app, an Automator workflow, a compiled AppleScript, an installer, a disk image and a Java archive. A file that came with a clone
/// carries no quarantine mark, so nothing asks before it runs.
const RUNS_WHEN_OPENED: [&str; 9] = ["command", "tool", "terminal", "app", "workflow", "scpt", "pkg", "dmg", "jar"];

/// Whether the Mac would RUN the file and not show it: its kind, from the last word of its name whatever the capitals, is one of
/// `RUNS_WHEN_OPENED`, and so is the kind of the file that a link leads to (a name that says `.txt` for a link to a script runs the script).
/// A file that is not there is judged by its name. What runs by its mode and not by its kind (a program with no extension and an execute
/// bit) is not read here: the Mac's own choice for it is not known from its name.
///
/// What a link leads to is asked of the disk on a thread of its own and waited for a blink (`ask`): a path that does not answer is NOT known to be one that is safe to open, so it is taken for one that runs, and
/// it is shown or opened as text, which starts nothing.
pub fn runs_when_opened(path: &Path) -> bool {
    let runs = |path: &Path| path.extension().and_then(|kind| kind.to_str()).is_some_and(|kind| RUNS_WHEN_OPENED.iter().any(|known| kind.eq_ignore_ascii_case(known)));
    if runs(path) {
        return true;
    }
    let asked = path.to_path_buf();
    ask(path, move || crate::os_fs::canonical(&asked).is_ok_and(|real| runs(&real))).unwrap_or(true)
}

/// The arguments for `open`: the one place that makes them, so that every door that opens a path of this Mac passes the same rule (b361, the
/// preview's `Open` had none while the Files menu's had it). A file that runs when the Mac opens it is never handed to the Mac to be opened as
/// it chooses: `Default` becomes `Text`, so that choosing `Open` on a file of a folder never starts it, and `Show` of a folder that runs (an
/// app, a workflow) reveals it with `-R` as it does a file, since `open` on the folder itself launches it. A person who means to run one does it in
/// Finder. This is the Mac's shape of them; `open_arguments_as` says which system's.
pub fn open_arguments(path: &Path, how: Open) -> Vec<std::ffi::OsString> {
    let runs = runs_when_opened(path);
    let mut arguments: Vec<std::ffi::OsString> = Vec::new();
    match how {
        Open::Show if runs || !is_folder(path).unwrap_or(false) => arguments.push("-R".into()),
        Open::Text => arguments.push("-t".into()),
        Open::Default if runs => arguments.push("-t".into()),
        Open::With(app) => {
            arguments.push("-a".into());
            arguments.push(app.into());
        }
        Open::Show | Open::Default => {}
    }
    arguments.push(path.into());
    arguments
}

/// What the system is asked to do with a path, for a Windows (`windows`) or for the Mac and the rest: the one place that makes the arguments of either, so that every door passes the same
/// rule on both. A test reads the Mac's shape on every system (`os_words::windows_words`), and the Windows shape through here.
pub fn open_arguments_as(windows: bool, path: &Path, how: Open) -> Vec<std::ffi::OsString> {
    if windows { explorer_arguments(path, how) } else { open_arguments(path, how) }
}

/// The program that a Windows is asked to start for a way of opening a path (`windows_door`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum WindowsProgram {
    /// Explorer: shows a path (a file selected in its folder, a folder opened), and opens a file that does not run with the app that Windows has for its kind.
    Explorer,
    /// Notepad, which every Windows has: a file is shown as text in it, and nothing is run.
    Notepad,
    /// The program that the person named for their files (`Open::With`: the `editor` of the config), which they have said is to open them.
    Named(&'static str),
}

/// The program and the arguments for a path, as `open_arguments` is what a Mac's `open` is given (build228 t7). A file is shown SELECTED in its folder and is never given to Explorer by itself
/// when it would run (a program, a script, a shortcut: `os_exec::runs_when_opened_on_windows`, which asks the kind of what a link leads to as well); a folder is opened. The Files menu's `Open`
/// gives Explorer a file that does not run, for the app that Windows has for it, and shows one that does as text, as the Mac's `open_arguments` does with `-t`; `Text` is Notepad's and `With` is the
/// program that was named. Explorer reads no more than `EXPLORER_READS` units of a path: of a longer one it is given the last folder above it that it reads.
fn windows_door(path: &Path, how: Open) -> (WindowsProgram, Vec<std::ffi::OsString>) {
    let spelling = explorer_spelling(path);
    let spelled = spelling.to_string_lossy().into_owned();
    // Asked of the disk on a thread of its own and waited for a blink (`is_folder`): a path that does not answer is shown, and not opened.
    let folder = || is_folder(path).unwrap_or(false);
    let door = match how {
        Open::Show if folder() => (WindowsProgram::Explorer, vec![spelling]),
        Open::Show => (WindowsProgram::Explorer, vec!["/select,".into(), spelling]),
        // A folder is opened, and a file that does not run is opened by what Windows has for its kind: Explorer runs neither.
        Open::Default | Open::Text if folder() => (WindowsProgram::Explorer, vec![spelling]),
        Open::Default if !crate::os_exec::runs_when_opened_on_windows(path) => (WindowsProgram::Explorer, vec![spelling]),
        Open::Default | Open::Text => (WindowsProgram::Notepad, vec![spelling]),
        Open::With(app) => (WindowsProgram::Named(app), vec![spelling]),
    };
    // Of a path that Explorer does not read for its length, the last folder above it that it does is what it is given: the window that it opens for the path itself is the Desktop or Documents.
    if door.0 == WindowsProgram::Explorer && spelled.encode_utf16().count() > EXPLORER_READS {
        return (WindowsProgram::Explorer, vec![folder_explorer_reads(&spelled).into()]);
    }
    door
}

/// The most units of UTF-16 in a path that Explorer reads: of a longer one, asked to show a file it opens the Desktop, and asked to open a folder it opens Documents, a window that nobody asked for.
const EXPLORER_READS: usize = 259;

/// The last folder above `spelled` (a path as `explorer_spelling` gives it) that Explorer reads: names are taken off the end until the rest is within `EXPLORER_READS`, down to the root of the disk
/// (`C:\`) or of the share (`\\host\share`) at the most.
fn folder_explorer_reads(spelled: &str) -> String {
    let mut parts: Vec<&str> = spelled.split('\\').collect();
    // `C:` is the one part that is the root of a disk, and `\\host\share` is the four that are the root of a share (two empty ones before the names).
    let root = if spelled.starts_with(r"\\") { 4 } else { 1 };
    while parts.len() > root && parts.join("\\").encode_utf16().count() > EXPLORER_READS {
        parts.pop();
    }
    let mut folder = parts.join("\\");
    if root == 1 && parts.len() == 1 {
        folder.push('\\');
    }
    folder
}

/// What Explorer is given as its command line for the arguments of `windows_door`: each path in quotes, and the switch `/select,` as it is. Rust quotes an argument that has a space in it and no
/// other, and Explorer reads a comma as it reads a space, so a folder called `a,b` was shown as the Desktop (a file in it) or Documents (the folder itself). A `\` at the end of a path would escape the
/// closing quote, so it is left off, but for the root of a disk (`C:\`), which has nothing that needs quotes.
#[cfg(any(all(windows, not(feature = "offscreen")), test))]
fn explorer_command_line(arguments: &[std::ffi::OsString]) -> std::ffi::OsString {
    let mut line = std::ffi::OsString::new();
    for (index, argument) in arguments.iter().enumerate() {
        if index > 0 {
            line.push(" ");
        }
        let text = argument.to_string_lossy();
        if text.starts_with('/') || (text.len() == 3 && text.ends_with(":\\")) {
            line.push(argument);
            continue;
        }
        line.push("\"");
        if text.ends_with('\\') {
            line.push(text.trim_end_matches('\\'));
        } else {
            line.push(argument);
        }
        line.push("\"");
    }
    line
}

/// What Explorer, or the program that the way names, is given for a path (`windows_door`).
fn explorer_arguments(path: &Path, how: Open) -> Vec<std::ffi::OsString> {
    windows_door(path, how).1
}

/// The program that `windows_door` names, by its whole path where it is a program of this computer that is found (`SystemRoot` for Explorer; the PATH for the one that was named): none where it is not
/// there, and then nothing is started. A program that was named with a place in it (`editor = "C:\Program Files\Notepad++\notepad++.exe"`) is the person's own way and is run as they wrote it
/// (`agents::way_to`); a bare name is looked for in the folders of the PATH, as the window last heard of them, and nowhere else.
#[cfg(any(not(feature = "offscreen"), test))]
fn windows_program(program: WindowsProgram) -> Option<PathBuf> {
    windows_program_within(program, crate::os_exec::dirs_within())
}

/// `windows_program` where the first answer of the folders is waited for `within`. This is a press, made on the thread of the window, and a folder of the PATH on a share that is gone holds a plain walk of the folders for
/// half a minute: a bare name is read from the kept answer of the folders (`agents::kept_programs::kept_find_or_first_within`), and a program that nobody has asked about is asked for now, once, and waited for `within` at
/// the most. A name that they have not answered for is not found yet and the press says so, as it says it of a name that is not there, and the next press finds it. A name with a place in it asks no folder at all (`agents::way_to`).
#[cfg(any(not(feature = "offscreen"), test))]
fn windows_program_within(program: WindowsProgram, within: std::time::Duration) -> Option<PathBuf> {
    match program {
        WindowsProgram::Explorer => Some(explorer_program()),
        WindowsProgram::Notepad => Some(crate::os_exec::text_editor()),
        WindowsProgram::Named(app) if crate::os_exec::has_separator(app) => crate::agents::way_to(app, &[]),
        WindowsProgram::Named(app) => match crate::agents::kept_programs::kept_find_or_first_within(app, within) {
            crate::agents::Seen::At(path) => Some(path),
            crate::agents::Seen::Missing | crate::agents::Seen::NotKnownYet => None,
        },
    }
}

/// What a person is told when the program that was to open a path is not there: its name and that it was not found, as `editor::go` says it of an editor (`Zed was not found`).
#[cfg(any(not(feature = "offscreen"), test))]
fn missing_words(program: WindowsProgram) -> String {
    match program {
        WindowsProgram::Explorer => tr!("Explorer was not found").to_string(),
        WindowsProgram::Notepad => tr!("Notepad was not found").to_string(),
        WindowsProgram::Named(app) => tr_f!("{app} was not found", app = app),
    }
}

/// A path as Explorer takes it: `\` between the names (a path that was joined with `/` has both) and no `\\?\` in front of a drive or a share, which Explorer does not read as a place.
fn explorer_spelling(path: &Path) -> std::ffi::OsString {
    let text = path.to_string_lossy();
    let plain = match text.strip_prefix(r"\\?\UNC\") {
        Some(rest) => format!(r"\\{rest}"),
        None => text.strip_prefix(r"\\?\").unwrap_or(&text).to_string(),
    };
    plain.replace('/', "\\").into()
}

#[cfg(feature = "offscreen")]
static OPENED: std::sync::Mutex<Vec<String>> = std::sync::Mutex::new(Vec::new());

/// What was asked of `open` in this run, a line each (an offscreen build only,
/// which does not open anything: there is a person's Mac under it).
#[cfg(feature = "offscreen")]
pub fn opened() -> Vec<String> {
    OPENED.lock().map(|list| list.clone()).unwrap_or_default()
}

/// Has the system open a path, as double-clicking it would; it is not waited for. The Mac's `open` does it there; on Windows Explorer shows a path or opens one that does not run, Notepad shows a
/// file as text, and the program that was named opens the file that it was named for (`windows_door`).
pub fn open(path: &Path, how: Open) {
    let _ = open_told(path, how);
}

/// `open`, and the words for a person when nothing could be started: the program that was named for the path is not there, or the system would not start it (`start`). A door that a person
/// presses for a program of their own choosing (`Open::With`: the `editor` of the config) says them, where a press that starts nothing and says nothing would look like a button that does
/// nothing; Explorer and Notepad are in every Windows, and the Mac's `open` in every Mac, so the rest of the doors do not ask. An offscreen build starts nothing and has nothing to say.
pub fn open_told(path: &Path, how: Open) -> Option<String> {
    let windows = crate::os_words::windows_words();
    let arguments = open_arguments_as(windows, path, how);
    #[cfg(feature = "offscreen")]
    {
        if !arguments.is_empty()
            && let Ok(mut list) = OPENED.lock()
        {
            list.push(arguments.iter().map(|part| part.to_string_lossy()).collect::<Vec<_>>().join(" "));
        }
        None
    }
    #[cfg(not(feature = "offscreen"))]
    {
        if windows { open_on_windows(path, how).err() } else { start(None, arguments).err() }
    }
}

/// What `open_told` does on a Windows: the program that `windows_door` names is started with the arguments that it makes, and what could not be started is told in words (`start`).
#[cfg(any(not(feature = "offscreen"), all(test, windows)))]
fn open_on_windows(path: &Path, how: Open) -> Result<(), String> {
    let (program, arguments) = windows_door(path, how);
    start(Some(program), arguments)
}

/// Starts the program that does what `open_arguments_as` made the arguments for: the one that `windows_door` names on Windows (`windows`), `/usr/bin/open` elsewhere. Nothing is started for no
/// arguments. A program that is not there, or that the system will not start, is told in words (`missing_words`, and what the system said, `io_words::not_started`) and not left as nothing.
/// On Windows Explorer is given the one line that `explorer_command_line` makes of its arguments, and every other program its arguments one by one.
#[cfg(any(not(feature = "offscreen"), test))]
fn start(windows: Option<WindowsProgram>, arguments: Vec<std::ffi::OsString>) -> Result<(), String> {
    use std::process::Stdio;
    if arguments.is_empty() {
        return Ok(());
    }
    let mut command = match windows {
        Some(program) => {
            let Some(found) = windows_program(program) else { return Err(missing_words(program)) };
            crate::os_exec::command(found)
        }
        None => std::process::Command::new("/usr/bin/open"),
    };
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt as _;
        if windows == Some(WindowsProgram::Explorer) {
            command.raw_arg(explorer_command_line(&arguments));
        } else {
            command.args(arguments);
        }
    }
    #[cfg(not(windows))]
    {
        command.args(arguments);
    }
    command.stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null());
    command.spawn().map(crate::os_process::leave_to_itself).map_err(|error| crate::io_words::not_started(command.get_program().to_string_lossy(), &error))
}

/// Explorer of this Windows by its whole path: it stands in the Windows folder that `SystemRoot` names, and a bare name is looked for in more places than that.
#[cfg(any(not(feature = "offscreen"), test))]
fn explorer_program() -> PathBuf {
    std::env::var_os("SystemRoot").map(PathBuf::from).filter(|root| root.is_absolute()).unwrap_or_else(|| PathBuf::from(r"C:\Windows")).join("explorer.exe")
}

/// A path as it is reached from a folder: below it, or up from it by `..`
/// when they share more than the root of the disk, and not too far up.
pub(crate) fn relative_to(path: &Path, base: &Path) -> Option<PathBuf> {
    use std::path::Component;
    let path: Vec<_> = path.components().collect();
    let base: Vec<_> = base.components().collect();
    // Windows takes `C:\Work` for `c:\work`, and a disk with `\\?\` in front for the same disk: two parts are one where the system takes them for one place.
    let same = |a: &Component, b: &Component| a == b || crate::os_fs::same_place(Path::new(a.as_os_str()), Path::new(b.as_os_str()));
    let common = path.iter().zip(&base).take_while(|(a, b)| same(a, b)).count();
    let ups = base.len() - common;
    // More than the root of a disk or of a share must be shared: on Windows that root is two parts (`C:` and the `\` after it), on a Unix it is one.
    let root = base.iter().take_while(|part| matches!(part, Component::Prefix(_) | Component::RootDir)).count();
    if common <= root.max(1) || ups > 4 {
        return None;
    }
    let mut way = PathBuf::new();
    for _ in 0..ups {
        way.push("..");
    }
    for part in &path[common..] {
        way.push(part);
    }
    Some(way)
}

/// What goes on the line for a file: its path from the folder the pane is in
/// (the whole path where that is far from it), as an agent is mentioned a file
/// by `@`, and as a shell is told one, quoted when it has to be.
pub fn mention(path: &Path, base: &Path, for_agent: bool) -> String {
    // A file of a computer of another kind than this window's own is reached in the words of that computer, not of this system (`far_path`).
    let shown = if crate::far_path::is_foreign(path) {
        crate::far_path::relative(base, path).map(PathBuf::from)
    } else {
        relative_to(path, base)
    };
    let shown = shown.unwrap_or_else(|| path.to_path_buf());
    // A control character in a name would reach the pane as a key (a line break sends the line, Ctrl-C or Esc cuts it, and
    // quotes do not stop a line editor from seeing it): it is put as U+FFFD, as `to_string_lossy` puts what is not text.
    let text: String = shown.to_string_lossy().chars().map(|ch| if ch.is_control() { '\u{fffd}' } else { ch }).collect();
    if for_agent {
        // `@name` ends at a space: a name that has one is put in quotes after the `@`.
        if text.contains(char::is_whitespace) { format!("@\"{text}\"") } else { format!("@{text}") }
    } else {
        // It holds no control character now (they are U+FFFD above), so it is always quoted.
        crate::view::shell_quote(&text).unwrap_or_default()
    }
}

/// What goes on the line for several files at once: each as `mention` says it, one space between them, in the order they
/// are given (the order they were picked in). There is no space after the last: the line that takes it adds one, for what
/// the person types next.
pub fn mentions(paths: &[PathBuf], base: &Path, for_agent: bool) -> String {
    let names: Vec<String> = paths.iter().map(|path| mention(path, base, for_agent)).collect();
    names.join(" ")
}

// Why a name cannot be used for a new file or folder on this computer (the Files panel, and a plan's Save to file).
pub(crate) mod names;

#[cfg(test)]
mod hostile_tests;

#[cfg(test)]
mod open_guard_tests;

#[cfg(test)]
mod plain_read_tests;

// A chain of folders that hold one folder each is one line (b5190).
#[cfg(test)]
mod compact_tests;

// What Explorer is asked to do with a path on Windows (uild202_win_left_after_build199, x3).
#[cfg(test)]
mod explorer_tests;

// The line that Explorer is started with, and the place that it is shown for a path that it does not read.
#[cfg(test)]
mod explorer_line_tests;

// The doors that show and open a path, run on a Windows: Explorer for real, and a stand-in where the program of the PC must not be started.
#[cfg(all(test, windows))]
mod windows_run_tests;

// The tool of the head that shuts every folder (b5191).
#[cfg(test)]
mod collapse_tests;

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;

    fn folder(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("cursio-files-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        dir
    }

    /// What the shell of a pane is told for `name` (`os_shell::typed_form`). A Unix types to the POSIX shell, so the literal given there is the one it has always
    /// had; Windows types to the shell that the computer which runs the test starts in a pane (PowerShell, `cmd`, or the one that `SHELL` names), and each quotes a
    /// name its own way (`cmd` puts a name with a `/` in `"`), so what is pinned there is that the name is told as that shell tells it.
    fn told(posix: &str, name: &str) -> String {
        if cfg!(unix) { posix.to_string() } else { crate::view::shell_quote(name).expect("a name with no control character has a spelling") }
    }

    fn names(rows: &[Row]) -> Vec<String> {
        rows.iter()
            .map(|row| match row {
                Row::Item { entry, depth, open } => {
                    format!("{}{}{}", "  ".repeat(*depth), entry.name, if entry.dir { if *open { "/-" } else { "/" } } else { "" })
                }
                Row::More { count, depth } => format!("{}+{count}", "  ".repeat(*depth)),
                Row::Waiting { depth } => format!("{}...", "  ".repeat(*depth)),
                Row::Shut { depth, .. } => format!("{}(shut)", "  ".repeat(*depth)),
            })
            .collect()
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
        let tree = Tree::new(dir.clone());
        assert_eq!(names(&tree.rows()), ["src/", ".gitignore", "Cargo.toml", "README.md"]);
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn following_updates_respects_a_fold_until_an_explicit_reveal() {
        let root = PathBuf::from("/project");
        let branch = root.join("src");
        let target = branch.join("nested");
        let mut tree = Tree::far(root.clone());
        tree.reveal(&target);
        assert!(tree.is_open(&branch));
        tree.toggle_deferred(&branch);
        tree.follow_directory(&target);
        assert!(!tree.is_open(&branch));
        tree.follow_directory(&root.join("other"));
        assert!(!tree.is_open(&branch));
        tree.reveal(&target);
        assert!(tree.is_open(&branch));
        tree.collapse_all();
        tree.follow_directory(&target);
        assert!(!tree.is_open(&branch));
    }

    #[test]
    fn a_folder_opens_and_closes_and_what_is_in_it_is_under_it() {
        let dir = folder("open");
        fs::create_dir_all(dir.join("a/b")).unwrap();
        fs::write(dir.join("a/one.txt"), "").unwrap();
        fs::write(dir.join("a/b/two.txt"), "").unwrap();
        let mut tree = Tree::new(dir.clone());
        assert_eq!(names(&tree.rows()), ["a/"]);
        tree.toggle(&dir.join("a"));
        assert_eq!(names(&tree.rows()), ["a/-", "  b/", "  one.txt"]);
        tree.toggle(&dir.join("a/b"));
        assert_eq!(names(&tree.rows()), ["a/-", "  b/-", "    two.txt", "  one.txt"]);
        // Closed, what is in it is not shown; opened again, it is as it was.
        tree.toggle(&dir.join("a"));
        assert_eq!(names(&tree.rows()), ["a/"]);
        tree.toggle(&dir.join("a"));
        assert_eq!(names(&tree.rows()), ["a/-", "  b/-", "    two.txt", "  one.txt"]);
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn the_files_known_so_far_are_those_of_the_folders_that_were_read_and_not_the_folders() {
        let dir = folder("known");
        fs::create_dir_all(dir.join("a/b")).unwrap();
        fs::write(dir.join("top.txt"), "").unwrap();
        fs::write(dir.join("a/one.txt"), "").unwrap();
        fs::write(dir.join("a/b/two.txt"), "").unwrap();
        let mut tree = Tree::new(dir.clone());
        // Only the root has been read.
        assert_eq!(tree.known_files(), ["top.txt"]);
        tree.toggle(&dir.join("a"));
        assert_eq!(tree.known_files(), ["a/one.txt", "top.txt"]);
        tree.toggle(&dir.join("a/b"));
        assert_eq!(tree.known_files(), ["a/b/two.txt", "a/one.txt", "top.txt"]);
        // A project on another computer has nothing until a folder comes.
        assert!(Tree::far(dir.clone()).known_files().is_empty());
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_path_is_revealed_by_opening_the_folders_down_to_it() {
        let dir = folder("reveal");
        fs::create_dir_all(dir.join("x/y/z")).unwrap();
        fs::write(dir.join("x/y/z/deep.txt"), "").unwrap();
        let mut tree = Tree::new(dir.clone());
        tree.reveal(&dir.join("x/y/z"));
        // Each folder on the way is open, and since b5190 they are the one line `x/y/z` (the folders hold one folder each): `compact_tests.rs` has the chain.
        assert_eq!(names(&tree.rows()), ["x/y/z/-", "  deep.txt"]);
        assert!(tree.is_open(&dir.join("x")) && tree.is_open(&dir.join("x/y")) && tree.is_open(&dir.join("x/y/z")));
        // Where it is not under the root, nothing happens.
        tree.reveal(Path::new("/"));
        assert_eq!(tree.rows().len(), 2);
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn what_changed_on_disk_is_seen_when_the_open_folders_are_read_again() {
        let dir = folder("refresh");
        fs::write(dir.join("a.txt"), "").unwrap();
        let mut tree = Tree::new(dir.clone());
        assert!(!tree.refresh(), "nothing changed");
        fs::write(dir.join("b.txt"), "").unwrap();
        assert!(tree.refresh());
        assert_eq!(names(&tree.rows()), ["a.txt", "b.txt"]);
        fs::remove_file(dir.join("a.txt")).unwrap();
        assert!(tree.refresh());
        assert_eq!(names(&tree.rows()), ["b.txt"]);
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_folder_with_too_much_in_it_says_how_much_more() {
        let dir = folder("many");
        for number in 0..disk::MOST + 7 {
            fs::write(dir.join(format!("f{number:05}")), "").unwrap();
        }
        let tree = Tree::new(dir.clone());
        let rows = tree.rows();
        assert_eq!(rows.len(), disk::MOST + 1);
        assert_eq!(rows.last(), Some(&Row::More { count: 7, depth: 0 }));
        let _ = fs::remove_dir_all(&dir);
    }

    #[cfg(unix)]
    #[test]
    fn a_folder_that_cannot_be_opened_is_a_row_that_says_so_and_not_an_empty_one() {
        use std::os::unix::fs::PermissionsExt;
        let dir = folder("shut");
        fs::create_dir_all(dir.join("closed")).unwrap();
        fs::create_dir_all(dir.join("bare")).unwrap();
        fs::write(dir.join("closed/inside.txt"), "x").unwrap();
        fs::set_permissions(dir.join("closed"), fs::Permissions::from_mode(0o000)).unwrap();
        // A program that runs as the owner of everything opens what is shut: nothing to tell apart.
        if fs::read_dir(dir.join("closed")).is_ok() {
            fs::set_permissions(dir.join("closed"), fs::Permissions::from_mode(0o755)).unwrap();
            let _ = fs::remove_dir_all(&dir);
            return;
        }
        let mut tree = Tree::new(dir.clone());
        tree.toggle(&dir.join("closed"));
        tree.toggle(&dir.join("bare"));
        let rows = tree.rows();
        assert_eq!(rows.len(), 3, "{rows:?}");
        assert!(matches!(&rows[0], Row::Item { entry, open: true, .. } if entry.name == "bare"), "{rows:?}");
        let shut: Vec<_> = rows.iter().filter(|row| matches!(row, Row::Shut { .. })).collect();
        assert_eq!(shut, [&Row::Shut { depth: 1, why: std::io::ErrorKind::PermissionDenied }], "{rows:?}");
        assert_eq!(disk::list(&dir.join("closed")).shut, Some(std::io::ErrorKind::PermissionDenied));
        assert_eq!(disk::list(&dir.join("bare")).shut, None, "a folder that has nothing in it is opened and is empty");
        fs::set_permissions(dir.join("closed"), fs::Permissions::from_mode(0o755)).unwrap();
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_tree_whose_folder_is_taken_away_says_so_at_its_root_once_it_looks_again() {
        let dir = folder("root-gone");
        let mut tree = Tree::new(dir.clone());
        assert_eq!(tree.root_shut(), None, "a folder that is read is not shut");
        fs::remove_dir_all(&dir).unwrap();
        assert!(tree.refresh(), "the folder that was there is not");
        assert_eq!(tree.root_shut(), Some(std::io::ErrorKind::NotFound));
        assert!(tree.rows().is_empty());
        // The files of another computer are not read here: nothing is said of them.
        assert_eq!(Tree::far(dir).root_shut(), None);
    }

    #[test]
    fn a_root_that_the_background_reading_found_gone_stays_open_says_so_and_is_read_again_when_it_is_back() {
        let dir = folder("root-gone-and-back");
        fs::write(dir.join("a.txt"), "a").unwrap();
        let mut tree = Tree::new(dir.clone());
        assert_eq!(tree.rows().len(), 1, "the file is listed");
        fs::remove_dir_all(&dir).unwrap();
        // The window's own reading of the open folders found the root not there (`refresh_local_in_background`) and tells the tree so.
        assert!(tree.retain_existing_open_dirs(std::slice::from_ref(&dir)));
        assert_eq!(tree.root_shut(), Some(std::io::ErrorKind::NotFound), "not an empty folder: one that is not there");
        assert!(tree.rows().is_empty());
        assert_eq!(tree.wanted(), vec![dir.clone()], "the root is still asked for, so that the next reading sees it come back");
        assert!(!tree.retain_existing_open_dirs(std::slice::from_ref(&dir)), "said again, it is no news");
        // The disk is put back: the reading that follows lists it and the tree is what it was.
        fs::create_dir_all(&dir).unwrap();
        fs::write(dir.join("b.txt"), "b").unwrap();
        assert!(tree.fill(&dir, disk::list(&dir)));
        assert_eq!(tree.root_shut(), None);
        assert_eq!(tree.rows().len(), 1, "{:?}", tree.rows());
        // A folder inside the project that went away is let go, as it always was.
        fs::create_dir_all(dir.join("sub")).unwrap();
        tree.toggle(&dir.join("sub"));
        assert_eq!(tree.wanted().len(), 2, "the folder is opened");
        assert!(tree.retain_existing_open_dirs(&[dir.join("sub")]));
        assert_eq!(tree.wanted(), vec![dir.clone()]);
        let _ = fs::remove_dir_all(&dir);
    }

    #[cfg(unix)]
    #[test]
    fn a_folder_that_the_system_will_not_open_says_so_at_its_root() {
        use std::os::unix::fs::PermissionsExt;
        let dir = folder("root-shut");
        fs::set_permissions(&dir, fs::Permissions::from_mode(0o000)).unwrap();
        // A program that runs as the owner of everything opens what is shut: nothing to tell apart.
        if fs::read_dir(&dir).is_ok() {
            fs::set_permissions(&dir, fs::Permissions::from_mode(0o755)).unwrap();
            let _ = fs::remove_dir_all(&dir);
            return;
        }
        let tree = Tree::new(dir.clone());
        assert_eq!(tree.root_shut(), Some(std::io::ErrorKind::PermissionDenied));
        fs::set_permissions(&dir, fs::Permissions::from_mode(0o755)).unwrap();
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn the_tree_knows_the_branch_and_sees_it_change() {
        let dir = folder("branch");
        fs::create_dir_all(dir.join("clone/.git")).unwrap();
        fs::write(dir.join("clone/.git/HEAD"), "ref: refs/heads/feature/tree\n").unwrap();
        let mut tree = Tree::new(dir.join("clone"));
        assert_eq!(tree.branch(), Some("feature/tree"));
        fs::write(dir.join("clone/.git/HEAD"), "ref: refs/heads/main\n").unwrap();
        assert!(tree.refresh());
        assert_eq!(tree.branch(), Some("main"));
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_line_is_found_for_a_path_that_is_shown() {
        let dir = folder("line");
        fs::create_dir_all(dir.join("a")).unwrap();
        fs::write(dir.join("a/one.txt"), "").unwrap();
        fs::write(dir.join("z.txt"), "").unwrap();
        let mut tree = Tree::new(dir.clone());
        assert_eq!(tree.line_of(&dir.join("z.txt")), Some(1));
        assert_eq!(tree.line_of(&dir.join("a/one.txt")), None, "its folder is closed");
        tree.toggle(&dir.join("a"));
        assert_eq!(tree.line_of(&dir.join("a/one.txt")), Some(1));
        assert_eq!(tree.line_of(&dir.join("z.txt")), Some(2));
        let _ = fs::remove_dir_all(&dir);
    }

    fn listing(names: &[&str], at: &Path) -> Listing {
        Listing {
            entries: names
                .iter()
                .map(|name| match name.strip_suffix('/') {
                    Some(folder) => Entry { path: at.join(folder), name: folder.to_string(), dir: true, link: false, target: None, ignored: false },
                    None => Entry { path: at.join(name), name: name.to_string(), dir: false, link: false, target: None, ignored: false },
                })
                .collect(),
            more: 0,
            shut: None,
        }
    }

    #[test]
    fn the_files_of_another_computer_wait_to_be_told_and_are_never_read_here() {
        // Nothing of this is on this disk.
        let root = PathBuf::from("/cursio/far/away/app");
        let mut tree = Tree::far(root.clone());
        assert!(tree.is_waiting());
        assert_eq!(names(&tree.rows()), ["..."]);
        assert_eq!(tree.wanted(), vec![root.clone()]);
        assert!(!tree.refresh(), "it is not read here");
        // What came is shown, and said again it is not news.
        assert!(tree.fill(&root, listing(&["src/", "Cargo.toml"], &root)));
        assert!(!tree.fill(&root, listing(&["src/", "Cargo.toml"], &root)));
        assert!(!tree.is_waiting());
        assert_eq!(names(&tree.rows()), ["src/", "Cargo.toml"]);
        // A folder that is opened waits for what is in it.
        tree.toggle(&root.join("src"));
        assert_eq!(names(&tree.rows()), ["src/-", "  ...", "Cargo.toml"]);
        assert_eq!(tree.wanted(), [root.clone(), root.join("src")]);
        assert!(tree.fill(&root.join("src"), listing(&["main.rs"], &root.join("src"))));
        assert_eq!(names(&tree.rows()), ["src/-", "  main.rs", "Cargo.toml"]);
        // What is said of a folder that is closed is not kept.
        tree.toggle(&root.join("src"));
        assert!(!tree.fill(&root.join("src"), listing(&["other.rs"], &root.join("src"))));
        tree.toggle(&root.join("src"));
        assert_eq!(names(&tree.rows()), ["src/-", "  main.rs", "Cargo.toml"], "as it was told, until it is told again");
        // The branch.
        assert_eq!(tree.branch(), None);
        assert!(tree.set_branch(Some("main".into())));
        assert!(!tree.set_branch(Some("main".into())));
        assert_eq!(tree.branch(), Some("main"));
    }

    #[test]
    fn a_path_on_another_computer_is_revealed_without_looking_at_this_disk() {
        let root = PathBuf::from("/cursio/far/away/app");
        let mut tree = Tree::far(root.clone());
        tree.reveal(&root.join("a/b"));
        assert_eq!(tree.wanted(), [root.clone(), root.join("a"), root.join("a/b")]);
        // Each is asked for as that computer writes it, with a `/`, in a window of any system (to a Mac a `\` is a letter of a name).
        let asked: Vec<String> = tree.wanted().iter().map(|dir| crate::far::text_of(dir)).collect();
        assert_eq!(asked, ["/cursio/far/away/app", "/cursio/far/away/app/a", "/cursio/far/away/app/a/b"]);
        // Not under the root: nothing happens.
        tree.reveal(Path::new("/etc"));
        assert_eq!(tree.wanted().len(), 3);
    }

    /// The root of a project on a computer of the other kind than this window's own (a Mac or a Linux in a Windows window, Windows in the others),
    /// as that computer writes it, and the separator it writes a way down with.
    fn far_root() -> (&'static str, &'static str) {
        if cfg!(windows) { ("/Users/x/proj", "/") } else { (r"C:\Users\x\proj", r"\") }
    }

    /// What a far end says a folder has (a `/` after a name is a folder), as the tree takes it.
    fn told_listing(names: &[&str], at: &Path) -> Listing {
        let items = names
            .iter()
            .map(|name| match name.strip_suffix('/') {
                Some(folder) => crate::far::Item { name: folder.into(), dir: true, link: false, target: None },
                None => crate::far::Item { name: name.to_string(), dir: false, link: false, target: None },
            })
            .collect();
        crate::far::Told { items, ..crate::far::Told::default() }.listing(at)
    }

    /// The path of the line that has this name.
    fn path_of(tree: &Tree, name: &str) -> PathBuf {
        let found = tree.rows().into_iter().find_map(|row| match row {
            Row::Item { entry, .. } if entry.name == name => Some(entry.path),
            _ => None,
        });
        found.unwrap_or_else(|| panic!("no line named {name}"))
    }

    #[test]
    fn the_files_of_a_computer_of_the_other_kind_are_asked_and_named_in_the_words_of_that_computer() {
        let (root_text, sep) = far_root();
        // A path as the computer says it (`C:\Users\x\proj\src\ui`), and as the tree writes one below the root (`C:\Users\x\proj/src/ui`).
        let said = |below: &str| PathBuf::from(format!("{root_text}{sep}{}", below.replace('/', sep)));
        let written = |below: &str| format!("{root_text}/{below}");
        let asked = |tree: &Tree| -> Vec<String> { tree.wanted().iter().map(|dir| crate::far::text_of(dir)).collect() };
        let root = PathBuf::from(root_text);
        let mut tree = Tree::far(root.clone());
        // Its pane is two folders down, as it says: each folder down to it is open, and asked for as that computer writes it.
        let cwd = said("src/ui");
        tree.reveal(&cwd);
        assert_eq!(asked(&tree), [root_text.to_string(), written("src"), written("src/ui")]);
        // What each of them has is under it, by the very paths that are open.
        assert!(tree.fill(&root, told_listing(&["src/", "a.rs"], &root)));
        let src = path_of(&tree, "src");
        assert_eq!(crate::far::text_of(&src), written("src"));
        assert!(tree.fill(&src, told_listing(&["ui/", "lib.rs"], &src)));
        let ui = path_of(&tree, "ui");
        assert!(tree.fill(&ui, told_listing(&["view.rs"], &ui)));
        assert_eq!(names(&tree.rows()), ["src/-", "  ui/-", "    view.rs", "  lib.rs", "a.rs"]);
        assert_eq!(asked(&tree).len(), 3, "nothing was opened twice");
        // The file that git says changed is the line of the file, and so is the path as the computer says it.
        assert!(tree.set_changes(vec![Change { path: "src/ui/view.rs".into(), mark: Mark::Modified, from: None }]));
        let changed = match tree.changed_rows().as_slice() {
            [Row::Item { entry, .. }] => entry.path.clone(),
            other => panic!("{other:?}"),
        };
        assert_eq!(crate::far::text_of(&changed), written("src/ui/view.rs"));
        assert_eq!(tree.line_of(&changed), Some(2));
        assert_eq!(tree.line_of(&said("src/ui/view.rs")), Some(2));
        assert_eq!(tree.mark_of(&changed), Some(Mark::Modified));
        // What is put on the line for it is its path from the pane's folder in that computer's words, or the whole one where it is not near.
        let file = said("src/ui/view.rs");
        assert_eq!(mention(&file, &cwd, true), "@view.rs");
        assert_eq!(mention(&file, &root, true), format!("@src{sep}ui{sep}view.rs"));
        assert_eq!(mention(&said("README.md"), &cwd, true), format!("@..{sep}..{sep}README.md"));
        let elsewhere = if cfg!(windows) { "/etc/hosts" } else { r"C:\Windows\hosts" };
        assert_eq!(mention(Path::new(elsewhere), &cwd, true), format!("@{elsewhere}"));
    }

    #[test]
    fn a_file_is_named_for_an_agent_with_an_at_and_for_a_shell_quoted() {
        let base = Path::new("/work/app");
        assert_eq!(mention(Path::new("/work/app/src/main.rs"), base, true), "@src/main.rs");
        assert_eq!(mention(Path::new("/work/app/src/main.rs"), base, false), told("src/main.rs", "src/main.rs"));
        assert_eq!(mention(Path::new("/work/app/my notes.md"), base, true), "@\"my notes.md\"");
        assert_eq!(mention(Path::new("/work/app/my notes.md"), base, false), told("'my notes.md'", "my notes.md"));
        // From a folder inside the project, the way up and down again.
        let inside = Path::new("/work/app/src/ui");
        assert_eq!(mention(Path::new("/work/app/README.md"), inside, true), "@../../README.md");
        assert_eq!(mention(Path::new("/work/app/src/main.rs"), inside, false), told("../main.rs", "../main.rs"));
        assert_eq!(mention(Path::new("/work/app/src/ui/view.rs"), inside, true), "@view.rs");
        // Not near the folder: the whole path, and it is the whole path where only the disk is shared.
        assert_eq!(mention(Path::new("/etc/hosts"), base, true), "@/etc/hosts");
        assert_eq!(mention(Path::new("/work/app/a.rs"), Path::new("/work/x/y/z/w/v/u"), true), "@/work/app/a.rs");
    }

    #[test]
    fn several_files_are_named_in_the_order_they_were_picked_one_space_apart() {
        let base = Path::new("/work/app");
        let picked = [PathBuf::from("/work/app/src/main.rs"), PathBuf::from("/work/app/my notes.md"), PathBuf::from("/work/app/Cargo.toml")];
        assert_eq!(mentions(&picked, base, true), "@src/main.rs @\"my notes.md\" @Cargo.toml");
        let (main, notes, cargo) = (told("src/main.rs", "src/main.rs"), told("'my notes.md'", "my notes.md"), told("Cargo.toml", "Cargo.toml"));
        assert_eq!(mentions(&picked, base, false), format!("{main} {notes} {cargo}"));
        // One file is its own name, and none is nothing: the line that takes them adds the space after.
        assert_eq!(mentions(&picked[..1], base, true), "@src/main.rs");
        assert_eq!(mentions(&[], base, true), "");
    }

    #[test]
    fn a_name_with_a_control_character_is_put_on_the_line_without_it() {
        let base = Path::new("/work/app");
        // The line break, Ctrl-C, Esc, CR and DEL are keys to a line editor; quotes do not hide them from it.
        let odd = Path::new("/work/app/a\u{3}b\u{1b}c\nd\re\u{7f}f");
        for for_agent in [false, true] {
            let said = mention(odd, base, for_agent);
            assert!(said.chars().all(|ch| !ch.is_control()), "{said:?}");
            assert!(said.bytes().all(|byte| byte >= 0x20 && byte != 0x7f), "{said:?}");
            assert_eq!(said.matches('\u{fffd}').count(), 5, "{said:?}");
        }
        // A name with a blank and a quote is still quoted as it was.
        let said = mention(Path::new("/work/app/it's\u{3}.md"), base, false);
        if cfg!(unix) {
            assert_eq!(said, "'it'\\''s\u{fffd}.md'");
        } else {
            // Windows types to the shell of the pane, which says a quote its own way (`os_shell` holds the spelling of each); what is the same for every
            // one of them is that the name is one word in quotes.
            assert!(said.starts_with(['\'', '"']) && said.ends_with(['\'', '"']) && said.contains("it") && said.contains("s\u{fffd}.md"), "{said}");
        }
    }

    fn found(files: &[&str], query: &str) -> Vec<String> {
        let files: Vec<String> = files.iter().map(|file| file.to_string()).collect();
        find(&files, query, 50).into_iter().map(|at| files[at].clone()).collect()
    }

    #[test]
    fn a_few_letters_find_the_file_and_the_name_counts_for_more_than_the_folders() {
        let files = [
            "docs/workspace-notes.md",
            "src/workspace.rs",
            "src/complete.rs",
            "src/rail_ui.rs",
            "README.md",
            "Cargo.toml",
            "workspace/other/thing.rs",
        ];
        // The name that starts with it, the shorter first; then the folder that has it.
        assert_eq!(found(&files, "workspace"), ["src/workspace.rs", "docs/workspace-notes.md", "workspace/other/thing.rs"]);
        // Letters in that order, not next to one another.
        assert_eq!(found(&files, "wsp"), ["src/workspace.rs", "docs/workspace-notes.md", "workspace/other/thing.rs"]);
        // Capitals do not matter, in the query or in the name.
        assert_eq!(found(&files, "readme"), ["README.md"]);
        assert_eq!(found(&files, "CARGO"), ["Cargo.toml"]);
        // Words: each one in the path.
        assert_eq!(found(&files, "src comp"), ["src/complete.rs"]);
        assert_eq!(found(&files, "ui rail"), ["src/rail_ui.rs"]);
        // A path that is typed as it is.
        assert_eq!(found(&files, "src/work"), ["src/workspace.rs"]);
        // Nothing typed, and nothing that goes with it.
        assert!(found(&files, "").is_empty());
        assert!(found(&files, "   ").is_empty());
        assert!(found(&files, "zzzz").is_empty());
    }

    #[test]
    fn at_most_as_many_files_as_asked_for_are_found() {
        let files: Vec<String> = (0..300).map(|number| format!("src/part{number:03}.rs")).collect();
        assert_eq!(find(&files, "part", 40).len(), 40);
        assert_eq!(find(&files, "part", 1000).len(), 300);
        // Of equal worth, the order of the names.
        assert_eq!(files[find(&files, "part", 1)[0]], "src/part000.rs");
    }

    #[test]
    fn the_count_is_of_all_that_go_with_the_query_and_not_of_the_few_that_are_shown() {
        let files: Vec<String> = (0..300).map(|number| format!("src/part{number:03}.rs")).collect();
        let (shown, all) = find_counted(&files, "part", 40);
        assert_eq!((shown.len(), all), (40, 300));
        // What is shown is what `find` shows.
        assert_eq!(shown, find(&files, "part", 40));
        // Room for all of them: all are shown, and counted.
        let (shown, all) = find_counted(&files, "part", 1000);
        assert_eq!((shown.len(), all), (300, 300));
        // One goes with it: that one, and one.
        let (shown, all) = find_counted(&files, "part299", 40);
        assert_eq!((shown.iter().map(|at| files[*at].as_str()).collect::<Vec<_>>(), all), (vec!["src/part299.rs"], 1));
        // Nothing typed, and nothing that goes with it: no count.
        assert_eq!(find_counted(&files, "  ", 40), (Vec::new(), 0));
        assert_eq!(find_counted(&files, "zzz", 40), (Vec::new(), 0));
    }

    /// The characters of `path` that `marks` says, as the text they make: the letters a row would show stronger.
    fn marked(path: &str, query: &str) -> String {
        let places = marks(path, query);
        path.chars().enumerate().filter(|(at, _)| places.contains(at)).map(|(_, letter)| letter).collect()
    }

    /// Stretches as pairs, so that a list of one is not an array of one range, which clippy takes for a mistake.
    fn spans(ranges: Vec<std::ops::Range<usize>>) -> Vec<(usize, usize)> {
        ranges.into_iter().map(|range| (range.start, range.end)).collect()
    }

    #[test]
    fn the_letters_marked_are_the_ones_that_put_the_file_where_it_is() {
        // All of the name, the start of it, a piece of it: that piece, and the first one of it.
        assert_eq!(marks("src/main.rs", "main.rs"), (4..11).collect::<Vec<_>>());
        assert_eq!(marked("src/main.rs", "ma"), "ma");
        assert_eq!(marks("src/main.rs", "ma"), [4, 5]);
        assert_eq!(marks("src/domain.rs", "ma"), [6, 7]);
        // Capitals do not matter, and the letters are those of the path as it is written.
        assert_eq!(marked("README.md", "readme"), "README");
        assert_eq!(marked("src/Workspace.rs", "WORK"), "Work");
        // A piece of the folders when the name has none of it.
        assert_eq!(marks("src/main.rs", "src"), [0, 1, 2]);
        assert_eq!(marks("docs/guide/intro.md", "guide"), [5, 6, 7, 8, 9]);
        // Its letters in that order in the name, the earliest ones, not next to one another.
        assert_eq!(marks("src/workspace.rs", "wsp"), [4, 8, 9]);
        assert_eq!(marked("src/workspace.rs", "wsp"), "wsp");
        // And, when the name has not all of them, in the whole path.
        assert_eq!(marks("src/main.rs", "smr"), [0, 4, 9]);
        // Words: what each of them marks, together, once and in order.
        assert_eq!(marks("src/workspace.rs", "src work"), [0, 1, 2, 4, 5, 6, 7]);
        assert_eq!(marks("src/workspace.rs", "work wor"), [4, 5, 6, 7]);
        // What does not go with the query marks nothing, and nor does nothing.
        assert!(marks("src/main.rs", "zzz").is_empty());
        assert!(marks("src/main.rs", "").is_empty());
        assert!(marks("", "a").is_empty());
        // A word that is longer than the path has no place in it.
        assert!(marks("a", "abcdef").is_empty());
        // Letters that are not one byte are places of letters, and the ranges are those of their bytes.
        assert_eq!(marks("src/größe.rs", "ö"), [6]);
        assert_eq!(spans(marked_ranges("größe.rs", 4, &marks("src/größe.rs", "ö"))), [(2, 4)]);
    }

    #[test]
    fn a_file_goes_with_a_query_when_each_word_of_it_has_a_place_in_the_file_and_not_otherwise() {
        let files = [
            "docs/workspace-notes.md",
            "src/workspace.rs",
            "src/complete.rs",
            "src/rail_ui.rs",
            "README.md",
            "Cargo.toml",
            "workspace/other/thing.rs",
            "src/größe.rs",
        ];
        let all: Vec<String> = files.iter().map(|file| file.to_string()).collect();
        for query in ["workspace", "wsp", "readme", "CARGO", "src comp", "ui rail", "src/work", "zzzz", "rs", "o", "größe", "t m", "ö"] {
            let found: Vec<&str> = find(&all, query, 50).into_iter().map(|at| files[at]).collect();
            for file in files {
                // It goes with the query when each of the words has a place in it.
                let goes = query.split_whitespace().all(|word| !marks(file, word).is_empty());
                assert_eq!(goes, found.contains(&file), "{query:?} and {file}");
            }
        }
    }

    #[test]
    fn marked_letters_that_touch_are_one_stretch_in_the_part_of_the_path_a_row_shows() {
        let path = "src/workspace.rs";
        let places = marks(path, "wsp");
        // The name starts at the fifth character: its stretches are of the name's own bytes.
        assert_eq!(spans(marked_ranges("workspace.rs", 4, &places)), [(0, 1), (4, 6)]);
        // The folders are before it, and have none of them.
        assert!(marked_ranges("src", 0, &places).is_empty());
        let places = marks(path, "src work");
        assert_eq!(spans(marked_ranges("src", 0, &places)), [(0, 3)]);
        assert_eq!(spans(marked_ranges("workspace.rs", 4, &places)), [(0, 4)]);
        // Nothing is marked, and nothing is shown.
        assert!(marked_ranges("workspace.rs", 4, &[]).is_empty());
        assert!(marked_ranges("", 0, &[0, 1]).is_empty());
    }

    #[test]
    fn editors_are_those_whose_app_is_in_a_folder_of_apps() {
        let dir = folder("editors");
        fs::create_dir_all(dir.join("Zed.app")).unwrap();
        fs::create_dir_all(dir.join("Visual Studio Code.app")).unwrap();
        fs::create_dir_all(dir.join("Other.app")).unwrap();
        // A file that is called like an app is not one.
        fs::write(dir.join("Cursor.app"), "").unwrap();
        let found = editors_in(&[dir.clone(), dir.join("nowhere")]);
        assert_eq!(found.iter().map(|editor| editor.name).collect::<Vec<_>>(), ["VS Code", "Zed"]);
        assert_eq!(found[0].app, "Visual Studio Code");
        assert!(editors_in(&[]).is_empty());
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn the_editors_that_came_later_are_found_by_their_apps_in_the_order_of_the_list_and_one_that_is_not_there_is_left_out() {
        let dir = folder("editors-later");
        for app in ["TextMate", "BBEdit", "Lapce", "VSCodium", "Trae", "Positron"] {
            fs::create_dir_all(dir.join(format!("{app}.app"))).unwrap();
        }
        let found = editors_in(std::slice::from_ref(&dir));
        assert_eq!(found.iter().map(|editor| editor.app).collect::<Vec<_>>(), ["VSCodium", "Trae", "Positron", "Lapce", "BBEdit", "TextMate"], "Void is not here and does not show");
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn open_is_asked_to_show_a_file_in_finder_to_open_a_folder_and_to_use_an_app() {
        let dir = folder("open-args");
        fs::write(dir.join("a.txt"), "").unwrap();
        let args = |path: &Path, how| open_arguments(path, how).iter().map(|part| part.to_string_lossy().into_owned()).collect::<Vec<_>>();
        let file = dir.join("a.txt");
        let file = file.to_string_lossy().into_owned();
        let folder = dir.to_string_lossy().into_owned();
        assert_eq!(args(&dir.join("a.txt"), Open::Show), ["-R".to_string(), file.clone()]);
        assert_eq!(args(&dir, Open::Show), [folder]);
        assert_eq!(args(&dir.join("a.txt"), Open::Default), vec![file.clone()]);
        // The editor for text is asked for by its own switch, so that a `.toml` or a `.json` claimed by another app still opens in it.
        assert_eq!(args(&dir.join("a.txt"), Open::Text), ["-t".to_string(), file.clone()]);
        assert_eq!(args(&dir.join("a.txt"), Open::With("Zed")), ["-a".to_string(), "Zed".to_string(), file]);
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn what_git_says_has_changed_is_marked_in_the_tree_and_listed_by_itself() {
        let dir = folder("changes");
        fs::create_dir_all(dir.join("src")).unwrap();
        fs::write(dir.join("src/main.rs"), "").unwrap();
        fs::write(dir.join("README.md"), "").unwrap();
        let mut tree = Tree::new(dir.clone());
        assert_eq!(tree.changed(), 0);
        assert!(tree.rows().len() >= 2);
        let said = vec![
            Change { path: "README.md".into(), mark: Mark::Modified, from: None },
            Change { path: "fresh/".into(), mark: Mark::Untracked, from: None },
            Change { path: "src/main.rs".into(), mark: Mark::Deleted, from: None },
        ];
        assert!(tree.set_changes(said.clone()), "the first thing said is news");
        assert!(!tree.set_changes(said), "the same again is not");
        assert_eq!(tree.changed(), 3);
        assert_eq!(tree.mark_of(&dir.join("README.md")), Some(Mark::Modified));
        assert_eq!(tree.mark_of(&dir.join("src/main.rs")), Some(Mark::Deleted));
        assert_eq!(tree.mark_of(&dir.join("src")), None);
        assert_eq!(tree.mark_of(&dir.join("fresh")), Some(Mark::Untracked));
        assert_eq!(tree.mark_of(&dir), None, "the root is no change of its own");
        assert_eq!(tree.mark_of(Path::new("/elsewhere/README.md")), None);
        assert_eq!(tree.changed_under(&dir.join("src")), 1);
        assert_eq!(tree.changed_under(&dir.join("fresh")), 0);
        // The list by itself has the paths from the root, and a folder that is all new as one line.
        let names: Vec<String> = tree
            .changed_rows()
            .iter()
            .filter_map(|row| match row {
                Row::Item { entry, depth: 0, .. } => Some(entry.name.clone()),
                _ => None,
            })
            .collect();
        assert_eq!(names, ["README.md", "fresh/", "src/main.rs"]);
        assert!(tree.set_changes(Vec::new()), "that nothing has changed now is news");
        let _ = fs::remove_dir_all(&dir);
    }
}

#[cfg(test)]
mod text_folding_tests;

#[cfg(test)]
mod text_folding_windows_tests;

#[cfg(test)]
mod windows_editor_tests;

#[cfg(test)]
mod names_tests;

#[cfg(all(test, windows))]
mod relative_windows_tests;
#[cfg(test)]
mod reveal_guard_tests;
// The tree of the Files panel lists what git ignores only when it was made so or told so (`show_ignored_files`, pack_wv_set_links item 8).
#[cfg(test)]
mod ignored_tests;
// A folder on a mount that does not answer is not read by the thread that draws the window (`ask`).
#[cfg(all(test, feature = "gui"))]
mod stuck_tests;
