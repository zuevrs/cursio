//! The files of a folder, as a tree to look at and take a name from.
//!
//! It is not an editor, and not a file manager: it is the project beside the
//! panes, so that the name of a file can be put on the line of an agent with
//! one click instead of being typed. A folder is read when it is opened, and
//! again now and then while it is looked at; what the `.gitignore` of the
//! project leaves out (`target`, `node_modules`) is not listed, as `git` would
//! not list it.

use crate::disk::{self, Change, Changes, Listing};
pub use crate::disk::{Entry, Mark, branch_of, index, root_of};
use std::collections::{BTreeSet, HashMap};
use std::path::{Path, PathBuf};

/// A line of the tree as it is shown.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Row {
    /// A file or a folder, how deep in the tree it is, and whether the folder is open.
    Item { entry: Entry, depth: usize, open: bool },
    /// What a folder has more than is listed, under the last of what is.
    More { count: usize, depth: usize },
    /// A folder that is open on another computer, and has not been heard from yet.
    Waiting { depth: usize },
}

/// The files under a folder, the folders that are open, and what was last
/// found in each of them.
pub struct Tree {
    root: PathBuf,
    /// The branch the project is on, when it is a clone.
    branch: Option<String>,
    open: BTreeSet<PathBuf>,
    listings: HashMap<PathBuf, Listing>,
    /// The files are on another computer. Nothing is read here: what the
    /// folders that are open have is asked of it (`wanted`) and put in as it
    /// comes (`fill`), out of the way of the window.
    far: bool,
    /// What git says has changed in the project, as it was last asked.
    changes: Changes,
}

impl Tree {
    /// The files of a project, its first level open.
    pub fn new(root: PathBuf) -> Tree {
        let mut tree = Tree {
            branch: branch_of(&root),
            open: BTreeSet::new(),
            listings: HashMap::new(),
            root,
            far: false,
            changes: Changes::default(),
        };
        tree.open.insert(tree.root.clone());
        tree.read(&tree.root.clone());
        tree
    }

    /// The files of a project on another computer, its first level open and
    /// nothing in it yet.
    pub fn far(root: PathBuf) -> Tree {
        let mut open = BTreeSet::new();
        open.insert(root.clone());
        Tree { root, branch: None, open, listings: HashMap::new(), far: true, changes: Changes::default() }
    }

    pub fn root(&self) -> &Path {
        &self.root
    }

    pub fn branch(&self) -> Option<&str> {
        self.branch.as_deref()
    }

    /// Which line of the tree a path is on, when it is shown.
    pub fn line_of(&self, path: &Path) -> Option<usize> {
        self.rows().iter().position(|row| matches!(row, Row::Item { entry, .. } if entry.path == path))
    }

    /// Whether a folder is open.
    pub fn is_open(&self, dir: &Path) -> bool {
        self.open.contains(dir)
    }

    /// Opens a folder, or closes it if it is open.
    pub fn toggle(&mut self, dir: &Path) {
        if self.open.remove(dir) {
            return;
        }
        self.open.insert(dir.to_path_buf());
        self.read(dir);
    }

    /// Opens every folder from the root down to a path, so that it is seen.
    pub fn reveal(&mut self, path: &Path) {
        let Ok(inside) = path.strip_prefix(&self.root) else { return };
        let mut at = self.root.clone();
        for part in inside.components() {
            if !self.open.contains(&at) {
                self.open.insert(at.clone());
                self.read(&at.clone());
            }
            at.push(part);
        }
        // The folder the path is, when it is one (what is on another computer is told by the pane being there).
        if at != self.root && (self.far || at.is_dir()) && !self.open.contains(&at) {
            self.open.insert(at.clone());
            self.read(&at);
        }
    }

    /// Reads the open folders again. Whether anything changed is the answer.
    /// What is on another computer is not read here.
    pub fn refresh(&mut self) -> bool {
        if self.far {
            return false;
        }
        let mut changed = false;
        let branch = branch_of(&self.root);
        if branch != self.branch {
            self.branch = branch;
            changed = true;
        }
        let open: Vec<PathBuf> = self.open.iter().cloned().collect();
        for dir in open {
            let now = disk::list(&dir);
            if self.listings.get(&dir) != Some(&now) {
                self.listings.insert(dir, now);
                changed = true;
            }
        }
        // A folder that went away is not open any more.
        let before = self.open.len();
        self.open.retain(|dir| dir.is_dir());
        changed || self.open.len() != before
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
        self.listings.insert(dir.to_path_buf(), listing);
        true
    }

    /// The branch, as the other computer said it. Whether that is news.
    pub fn set_branch(&mut self, branch: Option<String>) -> bool {
        if self.branch == branch {
            return false;
        }
        self.branch = branch;
        true
    }

    /// What git said has changed in the project. Whether that is news.
    pub fn set_changes(&mut self, list: Vec<Change>) -> bool {
        let now = Changes::new(list);
        if now == self.changes {
            return false;
        }
        self.changes = now;
        true
    }

    /// The files that have changed, as git said, in the order of the paths.
    pub fn changes(&self) -> &[Change] {
        self.changes.list()
    }

    /// How many files have changed.
    pub fn changed(&self) -> usize {
        self.changes.len()
    }

    /// Whether any file has.
    pub fn has_changes(&self) -> bool {
        !self.changes.is_empty()
    }

    /// A path from the root, as it is told to git.
    fn told_to_git(&self, path: &Path) -> Option<String> {
        let inside = path.strip_prefix(&self.root).ok()?.to_string_lossy().into_owned();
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
                entry: Entry { path: self.root.join(change.path.trim_end_matches('/')), name: change.path.clone(), dir: false },
                depth: 0,
                open: false,
            })
            .collect()
    }

    /// A folder that is open and is not known yet.
    pub fn is_waiting(&self) -> bool {
        self.open.iter().any(|dir| !self.listings.contains_key(dir))
    }

    fn read(&mut self, dir: &Path) {
        if !self.far {
            self.listings.insert(dir.to_path_buf(), disk::list(dir));
        }
    }

    /// The lines of the tree, from the top: a folder, and what is in it when it is open.
    pub fn rows(&self) -> Vec<Row> {
        let mut rows = Vec::new();
        self.add_rows(&self.root, 0, &mut rows);
        rows
    }

    fn add_rows(&self, dir: &Path, depth: usize, rows: &mut Vec<Row>) {
        let Some(listing) = self.listings.get(dir) else {
            if self.far && self.open.contains(dir) {
                rows.push(Row::Waiting { depth });
            }
            return;
        };
        for entry in &listing.entries {
            let open = entry.dir && self.open.contains(&entry.path);
            rows.push(Row::Item { entry: entry.clone(), depth, open });
            if open {
                self.add_rows(&entry.path, depth + 1, rows);
            }
        }
        if listing.more > 0 {
            rows.push(Row::More { count: listing.more, depth });
        }
    }
}

/// The files that go with what was typed, the best first, as places in
/// `files`. Every word of it has to be in the path, though not all in one
/// piece: `wsp` is in `src/workspace.rs`. A word that is in the name of the
/// file counts for more than one that is in the folders only, and of two files
/// that go as well the one with the shorter path comes first.
pub fn find(files: &[String], query: &str, most: usize) -> Vec<usize> {
    let words: Vec<String> = query.split_whitespace().map(str::to_lowercase).collect();
    if words.is_empty() {
        return Vec::new();
    }
    let mut scored: Vec<(i64, usize)> =
        files.iter().enumerate().filter_map(|(at, path)| score(path, &words).map(|score| (score, at))).collect();
    scored.sort_by(|a, b| {
        b.0.cmp(&a.0).then_with(|| files[a.1].len().cmp(&files[b.1].len())).then_with(|| files[a.1].cmp(&files[b.1]))
    });
    scored.truncate(most);
    scored.into_iter().map(|(_, at)| at).collect()
}

/// How well a path goes with the words, or not at all.
fn score(path: &str, words: &[String]) -> Option<i64> {
    let lower = path.to_lowercase();
    let name_at = lower.rfind('/').map_or(0, |at| at + 1);
    let (folders, name) = lower.split_at(name_at);
    let mut total = 0;
    for word in words {
        total += word_score(folders, name, word)?;
    }
    Some(total - lower.len() as i64)
}

/// How well one word is in a file: all of the name, the start of it, a piece
/// of it, a piece of the folders, then its letters in that order in the name,
/// and in the whole path.
fn word_score(folders: &str, name: &str, word: &str) -> Option<i64> {
    if name == word {
        return Some(5000);
    }
    if name.starts_with(word) {
        return Some(4000 - (name.len() - word.len()) as i64);
    }
    if let Some(at) = name.find(word) {
        return Some(3000 - at as i64);
    }
    if let Some(at) = folders.find(word) {
        return Some(2000 - at as i64);
    }
    if let Some(spread) = spread_of(name, word) {
        return Some(1500 - spread as i64);
    }
    let whole = format!("{folders}{name}");
    spread_of(&whole, word).map(|spread| 800 - spread as i64)
}

/// How many letters lie between the first and the last of a word's, when its
/// letters are in a text in that order; the earliest such places are taken.
fn spread_of(text: &str, word: &str) -> Option<usize> {
    let mut letters = word.chars();
    let mut want = letters.next()?;
    let (mut first, mut count) = (None, 0);
    for (at, have) in text.chars().enumerate() {
        if have == want {
            first.get_or_insert(at);
            count += 1;
            match letters.next() {
                Some(next) => want = next,
                None => return Some(at - first.unwrap_or(0) + 1 - count),
            }
        }
    }
    None
}

/// A program that opens a file to be worked on, as an app of the Mac.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Editor {
    /// What the menu calls it.
    pub name: &'static str,
    /// The name of the app, as `open -a` takes it.
    pub app: &'static str,
}

const EDITORS: [Editor; 4] = [
    Editor { name: "Cursor", app: "Cursor" },
    Editor { name: "VS Code", app: "Visual Studio Code" },
    Editor { name: "Zed", app: "Zed" },
    Editor { name: "Sublime Text", app: "Sublime Text" },
];

/// Those of the editors that are among the apps in these folders.
pub fn editors_in(apps: &[PathBuf]) -> Vec<Editor> {
    EDITORS.iter().filter(|editor| apps.iter().any(|dir| dir.join(format!("{}.app", editor.app)).is_dir())).copied().collect()
}

/// The editors this Mac has, looked for once.
pub fn editors() -> &'static [Editor] {
    static FOUND: std::sync::OnceLock<Vec<Editor>> = std::sync::OnceLock::new();
    FOUND.get_or_init(|| {
        let mut apps = vec![PathBuf::from("/Applications")];
        if let Some(home) = std::env::var_os("HOME") {
            apps.push(PathBuf::from(home).join("Applications"));
        }
        editors_in(&apps)
    })
}

/// What `open` is asked to do with a path.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Open {
    /// A file is shown in Finder, selected; a folder is opened there.
    Show,
    /// With the app the Mac has for it.
    Default,
    /// With an app that is named.
    With(&'static str),
}

/// The arguments for `open`.
pub fn open_arguments(path: &Path, how: Open) -> Vec<std::ffi::OsString> {
    let mut arguments: Vec<std::ffi::OsString> = Vec::new();
    match how {
        Open::Show if !path.is_dir() => arguments.push("-R".into()),
        Open::With(app) => {
            arguments.push("-a".into());
            arguments.push(app.into());
        }
        Open::Show | Open::Default => {}
    }
    arguments.push(path.into());
    arguments
}

#[cfg(feature = "offscreen")]
static OPENED: std::sync::Mutex<Vec<String>> = std::sync::Mutex::new(Vec::new());

/// What was asked of `open` in this run, a line each (an offscreen build only,
/// which does not open anything: there is a person's Mac under it).
#[cfg(feature = "offscreen")]
pub fn opened() -> Vec<String> {
    OPENED.lock().map(|list| list.clone()).unwrap_or_default()
}

/// Has the Mac open a path, as double-clicking it would; it is not waited for.
pub fn open(path: &Path, how: Open) {
    let arguments = open_arguments(path, how);
    #[cfg(feature = "offscreen")]
    if let Ok(mut list) = OPENED.lock() {
        list.push(arguments.iter().map(|part| part.to_string_lossy()).collect::<Vec<_>>().join(" "));
    }
    #[cfg(not(feature = "offscreen"))]
    {
        use std::process::{Command, Stdio};
        let _ = Command::new("/usr/bin/open")
            .args(arguments)
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn();
    }
}

/// A path as it is reached from a folder: below it, or up from it by `..`
/// when they share more than the root of the disk, and not too far up.
fn relative_to(path: &Path, base: &Path) -> Option<PathBuf> {
    let path: Vec<_> = path.components().collect();
    let base: Vec<_> = base.components().collect();
    let common = path.iter().zip(&base).take_while(|(a, b)| a == b).count();
    let ups = base.len() - common;
    if common < 2 || ups > 4 {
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
    let shown = relative_to(path, base).unwrap_or_else(|| path.to_path_buf());
    let text = shown.to_string_lossy();
    if for_agent {
        // `@name` ends at a space: a name that has one is put in quotes after the `@`.
        if text.contains(char::is_whitespace) { format!("@\"{text}\"") } else { format!("@{text}") }
    } else {
        crate::view::shell_quote(&text)
    }
}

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

    fn names(rows: &[Row]) -> Vec<String> {
        rows.iter()
            .map(|row| match row {
                Row::Item { entry, depth, open } => {
                    format!("{}{}{}", "  ".repeat(*depth), entry.name, if entry.dir { if *open { "/-" } else { "/" } } else { "" })
                }
                Row::More { count, depth } => format!("{}+{count}", "  ".repeat(*depth)),
                Row::Waiting { depth } => format!("{}...", "  ".repeat(*depth)),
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
    fn a_path_is_revealed_by_opening_the_folders_down_to_it() {
        let dir = folder("reveal");
        fs::create_dir_all(dir.join("x/y/z")).unwrap();
        fs::write(dir.join("x/y/z/deep.txt"), "").unwrap();
        let mut tree = Tree::new(dir.clone());
        tree.reveal(&dir.join("x/y/z"));
        assert_eq!(names(&tree.rows()), ["x/-", "  y/-", "    z/-", "      deep.txt"]);
        // Where it is not under the root, nothing happens.
        tree.reveal(Path::new("/"));
        assert_eq!(tree.rows().len(), 4);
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
                    Some(folder) => Entry { path: at.join(folder), name: folder.to_string(), dir: true },
                    None => Entry { path: at.join(name), name: name.to_string(), dir: false },
                })
                .collect(),
            more: 0,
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
        // Not under the root: nothing happens.
        tree.reveal(Path::new("/etc"));
        assert_eq!(tree.wanted().len(), 3);
    }

    #[test]
    fn a_file_is_named_for_an_agent_with_an_at_and_for_a_shell_quoted() {
        let base = Path::new("/work/app");
        assert_eq!(mention(Path::new("/work/app/src/main.rs"), base, true), "@src/main.rs");
        assert_eq!(mention(Path::new("/work/app/src/main.rs"), base, false), "src/main.rs");
        assert_eq!(mention(Path::new("/work/app/my notes.md"), base, true), "@\"my notes.md\"");
        assert_eq!(mention(Path::new("/work/app/my notes.md"), base, false), "'my notes.md'");
        // From a folder inside the project, the way up and down again.
        let inside = Path::new("/work/app/src/ui");
        assert_eq!(mention(Path::new("/work/app/README.md"), inside, true), "@../../README.md");
        assert_eq!(mention(Path::new("/work/app/src/main.rs"), inside, false), "../main.rs");
        assert_eq!(mention(Path::new("/work/app/src/ui/view.rs"), inside, true), "@view.rs");
        // Not near the folder: the whole path, and it is the whole path where only the disk is shared.
        assert_eq!(mention(Path::new("/etc/hosts"), base, true), "@/etc/hosts");
        assert_eq!(mention(Path::new("/work/app/a.rs"), Path::new("/work/x/y/z/w/v/u"), true), "@/work/app/a.rs");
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
            Change { path: "README.md".into(), mark: Mark::Modified },
            Change { path: "fresh/".into(), mark: Mark::Untracked },
            Change { path: "src/main.rs".into(), mark: Mark::Deleted },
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
