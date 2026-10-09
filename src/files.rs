//! The files of a folder, as a tree to look at and take a name from.
//!
//! It is not an editor, and not a file manager: it is the project beside the
//! panes, so that the name of a file can be put on the line of an agent with
//! one click instead of being typed. A folder is read when it is opened, and
//! again now and then while it is looked at; what the `.gitignore` of the
//! project leaves out (`target`, `node_modules`) is not listed, as `git` would
//! not list it.

use std::collections::{BTreeSet, HashMap};
use std::path::{Path, PathBuf};

/// The most that is listed of one folder: a folder with more has the rest
/// said as a number.
const MOST: usize = 1500;

/// What is never listed, whatever the ignore files say.
const NEVER: &[&str] = &[".git", ".DS_Store"];

/// One file or folder.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Entry {
    pub path: PathBuf,
    pub name: String,
    pub dir: bool,
}

/// A line of the tree as it is shown.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Row {
    /// A file or a folder, how deep in the tree it is, and whether the folder is open.
    Item { entry: Entry, depth: usize, open: bool },
    /// What a folder has more than is listed, under the last of what is.
    More { count: usize, depth: usize },
}

/// What was found in a folder.
#[derive(Clone, Debug, PartialEq, Eq)]
struct Listing {
    entries: Vec<Entry>,
    /// How many there were past the last one that is kept.
    more: usize,
}

/// The files under a folder, the folders that are open, and what was last
/// found in each of them.
pub struct Tree {
    root: PathBuf,
    /// The branch the project is on, when it is a clone.
    branch: Option<String>,
    open: BTreeSet<PathBuf>,
    listings: HashMap<PathBuf, Listing>,
}

impl Tree {
    /// The files of a project, its first level open.
    pub fn new(root: PathBuf) -> Tree {
        let mut tree = Tree { branch: branch_of(&root), open: BTreeSet::new(), listings: HashMap::new(), root };
        tree.open.insert(tree.root.clone());
        tree.read(&tree.root.clone());
        tree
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
        // The folder the path is, when it is one.
        if at != self.root && at.is_dir() && !self.open.contains(&at) {
            self.open.insert(at.clone());
            self.read(&at);
        }
    }

    /// Reads the open folders again. Whether anything changed is the answer.
    pub fn refresh(&mut self) -> bool {
        let mut changed = false;
        let branch = branch_of(&self.root);
        if branch != self.branch {
            self.branch = branch;
            changed = true;
        }
        let open: Vec<PathBuf> = self.open.iter().cloned().collect();
        for dir in open {
            let now = list(&dir);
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

    fn read(&mut self, dir: &Path) {
        self.listings.insert(dir.to_path_buf(), list(dir));
    }

    /// The lines of the tree, from the top: a folder, and what is in it when it is open.
    pub fn rows(&self) -> Vec<Row> {
        let mut rows = Vec::new();
        self.add_rows(&self.root, 0, &mut rows);
        rows
    }

    fn add_rows(&self, dir: &Path, depth: usize, rows: &mut Vec<Row>) {
        let Some(listing) = self.listings.get(dir) else { return };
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

/// What is in a folder, as `git` would list it: folders first, then files,
/// each by name. A folder that cannot be read has nothing in it.
fn list(dir: &Path) -> Listing {
    let walk = ignore::WalkBuilder::new(dir)
        .max_depth(Some(1))
        .hidden(false)
        .git_ignore(true)
        .git_exclude(true)
        .git_global(false)
        .parents(true)
        .require_git(false)
        .follow_links(false)
        .build();
    let mut entries: Vec<Entry> = walk
        .flatten()
        .filter(|found| found.depth() > 0)
        .filter_map(|found| {
            let name = found.file_name().to_string_lossy().into_owned();
            if NEVER.contains(&name.as_str()) {
                return None;
            }
            let dir = found.file_type().is_some_and(|kind| kind.is_dir());
            Some(Entry { path: found.into_path(), name, dir })
        })
        .collect();
    entries.sort_by(|a, b| b.dir.cmp(&a.dir).then_with(|| a.name.to_lowercase().cmp(&b.name.to_lowercase())));
    let more = entries.len().saturating_sub(MOST);
    entries.truncate(MOST);
    Listing { entries, more }
}

/// The project a folder is in: the nearest folder up from it that has a `.git`
/// (a folder for a clone, a file for a worktree), or the folder itself.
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

/// The branch a clone is on, from its `HEAD`; the first letters of the commit
/// when it is on none. A worktree has a file for its `.git` that says where
/// its own folder is.
pub fn branch_of(root: &Path) -> Option<String> {
    let git = root.join(".git");
    let dir = if git.is_file() {
        let text = std::fs::read_to_string(&git).ok()?;
        let target = Path::new(text.trim().strip_prefix("gitdir:")?.trim());
        if target.is_absolute() { target.to_path_buf() } else { root.join(target) }
    } else {
        git
    };
    let head = std::fs::read_to_string(dir.join("HEAD")).ok()?;
    let head = head.trim();
    match head.strip_prefix("ref: refs/heads/") {
        Some(name) if !name.is_empty() => Some(name.to_string()),
        Some(_) => None,
        None if head.len() >= 7 && head.chars().all(|c| c.is_ascii_hexdigit()) => Some(head[..7].to_string()),
        None => None,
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
        for number in 0..MOST + 7 {
            fs::write(dir.join(format!("f{number:05}")), "").unwrap();
        }
        let tree = Tree::new(dir.clone());
        let rows = tree.rows();
        assert_eq!(rows.len(), MOST + 1);
        assert_eq!(rows.last(), Some(&Row::More { count: 7, depth: 0 }));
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
        // Nothing above has one (the temp folder is not in a repository): the folder it is.
        assert_eq!(root_of(&dir.join("plain/sub")), dir.join("plain/sub"));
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
        // The tree knows it, and sees it change.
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
}
