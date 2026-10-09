//! What is on a disk, as the files of a project need it: what a folder has, which
//! folder a project is, which branch it is on, and every file of it.
//!
//! None of it is for a window: a computer with no screen answers for a window on
//! another one (see `far`), and a window asks of its own disk the same way.

use std::path::{Path, PathBuf};

/// The most that is listed of one folder: a folder with more has the rest
/// said as a number.
pub const MOST: usize = 1500;

/// What is never listed, whatever the ignore files say.
const NEVER: &[&str] = &[".git", ".DS_Store"];

/// One file or folder.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Entry {
    pub path: PathBuf,
    pub name: String,
    pub dir: bool,
}

/// What was found in a folder.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Listing {
    pub entries: Vec<Entry>,
    /// How many there were past the last one that is kept.
    pub more: usize,
}

/// What is in a folder, as `git` would list it: folders first, then files,
/// each by name. A folder that cannot be read has nothing in it.
pub fn list(dir: &Path) -> Listing {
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

/// The project a folder is in, and the branch it is on, when it is in one: the
/// nearest folder up from it that has a `.git`. The home folder is none,
/// though a `.git` may be in it, for the dotfiles: every folder that is in no
/// project of its own would be in that one. The root of the disk is none
/// either.
pub fn project_of(dir: &Path, home: Option<&Path>) -> Option<(PathBuf, Option<String>)> {
    let mut at = Some(dir);
    while let Some(here) = at {
        if home == Some(here) || here.parent().is_none() {
            return None;
        }
        if here.join(".git").exists() {
            return Some((here.to_path_buf(), branch_of(here)));
        }
        at = here.parent();
    }
    None
}

/// The most files of a project that are looked through by name.
const INDEXED: usize = 40_000;

/// Every file of a project, by its path from the root, as `git` would list
/// them (what the ignore files leave out is not there), in the order of the
/// names.
pub fn index(root: &Path) -> Vec<String> {
    let walk = ignore::WalkBuilder::new(root)
        .hidden(false)
        .git_ignore(true)
        .git_exclude(true)
        .git_global(false)
        .parents(true)
        .require_git(false)
        .follow_links(false)
        // Not gone into, and not just not listed: a `.git` has thousands of files.
        .filter_entry(|entry| {
            let name = entry.file_name().to_string_lossy();
            !NEVER.contains(&&*name)
        })
        .build();
    let mut found = Vec::new();
    for entry in walk.flatten() {
        if !entry.file_type().is_some_and(|kind| kind.is_file()) {
            continue;
        }
        if let Ok(path) = entry.path().strip_prefix(root) {
            found.push(path.to_string_lossy().into_owned());
            if found.len() >= INDEXED {
                break;
            }
        }
    }
    found.sort_unstable();
    found
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;

    fn folder(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("cursio-disk-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        dir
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
        let _ = fs::remove_dir_all(&dir);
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
}
