//! The projects that are worked in, to be gone back to by name.
//!
//! Nothing is registered by hand. A project is told from the folder a pane is
//! in: the nearest one up from it that has a `.git`. The latest few are kept,
//! so that one is found again from the palette, or from the files, without
//! its path being typed.

use std::path::{Path, PathBuf};

/// How many projects are kept.
pub const MOST: usize = 12;

/// A project, as it is when it is looked at.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Found {
    pub root: PathBuf,
    /// The branch it is on; the first letters of the commit when it is on none.
    pub branch: Option<String>,
}

/// What a project is called: the name of its folder.
pub fn name_of(root: &Path) -> String {
    root.file_name().map_or_else(|| "/".to_string(), |name| name.to_string_lossy().into_owned())
}

/// The project a folder is in: the nearest folder up from it that has a
/// `.git` (a folder for a clone, a file for a worktree). The home folder is
/// none, though a `.git` may be in it, for the dotfiles: every folder that
/// is in no project of its own would be in that one. The root of the disk is
/// none either.
pub fn find(dir: &Path, home: Option<&Path>) -> Option<Found> {
    crate::disk::project_of(dir, home).map(|(root, branch)| Found { root, branch })
}

/// A path as it is said to a person: the home folder is `~`.
pub fn shown(path: &Path, home: Option<&Path>) -> String {
    if let Some(home) = home
        && let Ok(rest) = path.strip_prefix(home)
    {
        return if rest.as_os_str().is_empty() { "~".to_string() } else { format!("~/{}", rest.display()) };
    }
    path.display().to_string()
}

/// Whether a folder is the project or inside it.
pub fn contains(root: &Path, dir: &Path) -> bool {
    dir.starts_with(root)
}

/// The projects that were worked in lately, the latest first.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Recents {
    list: Vec<PathBuf>,
}

impl Recents {
    /// What was kept: each once, and no more than are kept.
    pub fn new(saved: &[PathBuf]) -> Recents {
        let mut list: Vec<PathBuf> = Vec::new();
        for path in saved {
            if !list.contains(path) {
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
        if self.list.first().is_some_and(|first| first == root) {
            return false;
        }
        self.list.retain(|path| path != root);
        self.list.insert(0, root.to_path_buf());
        self.list.truncate(MOST);
        true
    }

    /// Knows a project without it being the latest: it goes behind the
    /// others, when there is room. Whether it was new is the answer.
    pub fn know(&mut self, root: &Path) -> bool {
        if self.list.len() >= MOST || self.list.iter().any(|path| path == root) {
            return false;
        }
        self.list.push(root.to_path_buf());
        true
    }

    /// Lets a project go, as when its folder is not there any more.
    pub fn forget(&mut self, root: &Path) -> bool {
        let before = self.list.len();
        self.list.retain(|path| path != root);
        self.list.len() != before
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;

    fn folder(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("cursio-projects-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        dir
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
        assert_eq!(name_of(&found.root), "app");
        // The folder itself, too.
        assert_eq!(find(&dir.join("app"), None).map(|found| found.root), Some(dir.join("app")));
        // A folder that is in none is in none.
        assert_eq!(find(&dir.join("plain/sub"), None), None);
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_worktree_is_a_project_and_a_detached_head_shows_the_commit() {
        let dir = folder("worktree");
        fs::create_dir_all(dir.join("main/.git/worktrees/side")).unwrap();
        fs::create_dir_all(dir.join("side/src")).unwrap();
        fs::write(dir.join("main/.git/worktrees/side/HEAD"), "0123456789abcdef0123456789abcdef01234567\n").unwrap();
        fs::write(dir.join("side/.git"), format!("gitdir: {}\n", dir.join("main/.git/worktrees/side").display())).unwrap();
        let found = find(&dir.join("side/src"), None).unwrap();
        assert_eq!(found.root, dir.join("side"));
        assert_eq!(found.branch.as_deref(), Some("0123456"));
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
        assert_eq!(find(Path::new("/"), None), None);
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

    #[test]
    fn what_is_inside_a_project_is_told_by_folders_not_by_letters() {
        assert!(contains(Path::new("/a/app"), Path::new("/a/app")));
        assert!(contains(Path::new("/a/app"), Path::new("/a/app/src")));
        assert!(!contains(Path::new("/a/app"), Path::new("/a/app2")));
        assert!(!contains(Path::new("/a/app"), Path::new("/a")));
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
}
