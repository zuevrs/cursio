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
    if let Some(home) = home {
        if let Ok(rest) = path.strip_prefix(home) {
            return if rest.as_os_str().is_empty() { "~".to_string() } else { format!("~/{}", rest.display()) };
        }
        #[cfg(feature = "offscreen")]
        if let Ok(after_private) = path.strip_prefix("/private")
            && let Ok(rest) = after_private.strip_prefix(home)
        {
            return if rest.as_os_str().is_empty() { "~".to_string() } else { format!("~/{}", rest.display()) };
        }
    }
    path.display().to_string()
}

/// Whether a folder is the project or inside it.
pub fn contains(root: &Path, dir: &Path) -> bool {
    dir.starts_with(root)
}

/// The folder that is named in the config (`~/Projects`): `~` is the home
/// folder. A name that is neither from the home folder nor from the root of the
/// disk is no folder here.
pub fn expand_root(named: &str, home: Option<&Path>) -> Option<PathBuf> {
    let named = named.trim();
    match named.strip_prefix("~/") {
        Some(rest) => home.map(|home| home.join(rest)),
        None if named.starts_with('/') => Some(PathBuf::from(named)),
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
/// two steps, that have a `.git` (a folder for a clone, a file for a worktree),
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
    found.sort_by_cached_key(|root| (name_of(root).to_lowercase(), root.clone()));
    found.dedup();
    found
}

fn look_for_projects(dir: &Path, home: Option<&Path>, depth: usize, looks: &mut usize, found: &mut Vec<PathBuf>) {
    if *looks >= SCAN_LOOKS {
        return;
    }
    *looks += 1;
    if dir.join(".git").exists() && home != Some(dir) {
        found.push(dir.to_path_buf());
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
        .filter(|folder| folder.is_dir() && !named.contains(folder))
        .collect()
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
        // A worktree has a file in place of the folder.
        fs::create_dir_all(dir.join("side")).unwrap();
        fs::write(dir.join("side/.git"), "gitdir: /elsewhere\n").unwrap();
        // What is not one, what a build leaves, what is hidden, and what is inside a project.
        fs::create_dir_all(dir.join("plain/notes")).unwrap();
        fs::create_dir_all(dir.join("node_modules/pkg/.git")).unwrap();
        fs::create_dir_all(dir.join(".hidden/proj/.git")).unwrap();
        fs::create_dir_all(dir.join("alpha/vendor/lib/.git")).unwrap();
        fs::create_dir_all(dir.join("alpha/sub/.git")).unwrap();
        let found = scan(std::slice::from_ref(&dir), None);
        let names: Vec<String> = found.iter().map(|root| root.strip_prefix(&dir).unwrap().display().to_string()).collect();
        assert_eq!(names, ["alpha", "work/deep", "outer/inner", "side", "Zeta"], "{names:?}");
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
