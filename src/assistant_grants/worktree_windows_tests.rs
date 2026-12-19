//! Where a Thread of work that changes files may begin, on a Windows disk, when the words of a place and the place are not the same thing: a way up (`..`) is read before the disk is asked, a junction (which an
//! account makes with no right of its own) leads out of the folder it stands in, and a drive can be made to stand for another folder. The disk is made up here, a table of what it says of the places that are
//! asked about, so no folder is read, made or linked and nothing of the system is changed. `isolation_tests` make a real Worktree and start in it; these are the cases where the disk is told to say another place
//! than the words do.

use super::guard::{Ground, place_ok};
use super::refusal::Refused;
use crate::assistant_tasks::record::{Access, Place};
use std::collections::BTreeMap;
use std::io;
use std::path::{Path, PathBuf};

const PROJECT: &str = r"C:\Users\me\Work\App";
const HOLDER: &str = r"C:\Users\me\Work\App-worktrees";
const TREE: &str = r"C:\Users\me\Work\App-worktrees\task-1";

/// The words of a place as Windows asks for it: letters of either case, either slash and a separator at the end are one place.
fn asked(words: &str) -> String {
    words.replace('/', "\\").trim_end_matches('\\').to_lowercase()
}

/// What a disk says of the places that are asked about: where each really is, with every link followed, in the letters that the disk keeps. What is not in the table is not there.
struct Told(BTreeMap<String, String>);

impl Told {
    /// The disk as it is when nothing has been moved: the project with two folders below it, the Worktree of the task with two folders below it, the Worktree of another task, and two folders whose names only begin as
    /// the Worktree's does.
    fn at_rest() -> Told {
        let mut told = Told(BTreeMap::new());
        let places = [
            PROJECT.to_string(),
            format!(r"{PROJECT}\src"),
            format!(r"{PROJECT}\packages\ui"),
            HOLDER.to_string(),
            TREE.to_string(),
            format!(r"{TREE}\src"),
            format!(r"{TREE}\packages\ui"),
            format!(r"{HOLDER}\task-2"),
            format!(r"{HOLDER}\task-2\src"),
            format!(r"{HOLDER}\task-10"),
            format!(r"{HOLDER}\task-1-evil"),
        ];
        for place in places {
            told = told.says(&place, &place);
        }
        told
    }

    /// From now on the place `words` is where `real` is: a way up that is read first, a junction, or a drive that stands for another folder.
    fn says(mut self, words: &str, real: &str) -> Told {
        self.0.insert(asked(words), real.to_string());
        self
    }

    /// From now on there is nothing at `words`.
    fn lacks(mut self, words: &str) -> Told {
        self.0.remove(&asked(words));
        self
    }
}

impl Ground for Told {
    fn real(&self, path: &Path) -> io::Result<PathBuf> {
        let words = path.to_string_lossy();
        let words = words.strip_prefix(r"\\?\").unwrap_or(&words);
        self.0.get(&asked(words)).map(PathBuf::from).ok_or_else(|| io::Error::new(io::ErrorKind::NotFound, "there is nothing there"))
    }

    fn is_folder(&self, path: &Path) -> bool {
        self.real(path).is_ok()
    }
}

/// The check as the start asks it: the Worktree (`tree`) and the folder for the work (`cwd`) that the task has, and the folder that the start is made in.
fn start(disk: &Told, tree: &str, cwd: &str, folder: &str) -> Result<(), Refused> {
    let place = Place { name: "task-1".into(), branch: "cursio/task-1".into(), path: tree.into(), cwd: cwd.into(), from: "main".into(), commit: "0123456".into() };
    place_ok(Access::Edit, Path::new(PROJECT), Some(&place), Path::new(folder), disk)
}

/// Whether the start was refused for the reason that work that changes files has to be in its Worktree.
fn isolated(got: Result<(), Refused>) -> bool {
    matches!(got, Err(Refused::Isolation { read_only: false, .. }))
}

#[test]
fn a_thread_starts_in_the_worktree_that_was_made_for_it_however_its_places_are_written() {
    let rest = Told::at_rest();
    assert_eq!(start(&rest, TREE, TREE, TREE), Ok(()), "the Worktree itself");
    let ui = format!(r"{TREE}\packages\ui");
    assert_eq!(start(&rest, TREE, &ui, &ui), Ok(()), "a folder below the Worktree, where the project is a folder of a repository");
    let low = "c:/users/me/work/app-worktrees/task-1";
    assert_eq!(start(&rest, low, low, low), Ok(()), "written in lower case and with slashes");
    let long = format!(r"\\?\{TREE}");
    assert_eq!(start(&rest, &long, &long, &long), Ok(()), "written in the long form");

    let inside = format!(r"{TREE}\src\..\packages\ui");
    let disk = Told::at_rest().says(&inside, &ui);
    assert_eq!(start(&disk, TREE, &inside, &inside), Ok(()), "a way up that stays in the Worktree");

    let far = Told::at_rest().says(TREE, r"D:\big\wt\task-1").says(&ui, r"D:\big\wt\task-1\packages\ui");
    assert_eq!(start(&far, TREE, &ui, &ui), Ok(()), "the Worktrees are kept on another drive, behind a junction");

    let other_drive = Told::at_rest().says(r"D:\wt\App\task-1", r"D:\wt\App\task-1");
    assert_eq!(start(&other_drive, r"D:\wt\App\task-1", r"D:\wt\App\task-1", r"D:\wt\App\task-1"), Ok(()), "a Worktree on another drive");
}

#[test]
fn a_folder_of_the_project_or_of_another_task_is_not_where_the_work_may_start() {
    let rest = Told::at_rest();
    assert!(isolated(start(&rest, TREE, TREE, PROJECT)), "the project's own folder");
    assert!(isolated(start(&rest, TREE, PROJECT, PROJECT)), "the folder that the task has stored is the project's");
    assert!(isolated(start(&rest, TREE, TREE, &format!(r"{HOLDER}\task-2"))), "the Worktree of another task");
    for sibling in ["task-10", "task-1-evil"] {
        let folder = format!(r"{HOLDER}\{sibling}");
        assert!(isolated(start(&rest, TREE, &folder, &folder)), "{sibling}: a name that only begins as the Worktree's does");
    }
    let shout = PROJECT.to_uppercase();
    assert!(isolated(start(&rest, &shout, &shout, &shout)), "a Worktree that is the project, in capital letters");
    let slashes = "c:/users/me/work/app";
    assert!(isolated(start(&rest, slashes, slashes, slashes)), "a Worktree that is the project, with slashes");
}

#[test]
fn a_way_up_that_leaves_the_worktree_is_refused_though_its_words_begin_in_it() {
    let up = [
        (format!(r"{TREE}\..\..\App"), PROJECT.to_string(), "the project"),
        (format!(r"{TREE}\src\..\..\..\App\src"), format!(r"{PROJECT}\src"), "a folder of the project"),
        (format!(r"{TREE}\..\task-2\src"), format!(r"{HOLDER}\task-2\src"), "a folder of another task's Worktree"),
    ];
    for (words, real, what) in up {
        let disk = Told::at_rest().says(&words, &real);
        assert!(isolated(start(&disk, TREE, &words, &words)), "{words} leads to {what}");
    }
}

#[test]
fn a_worktree_that_has_become_a_junction_into_the_project_or_over_it_is_refused() {
    let to = [(PROJECT.to_string(), "the project itself"), (format!(r"{PROJECT}\src"), "a folder inside the project"), (r"C:\Users\me\Work".to_string(), "the folder that holds the project")];
    for (real, what) in to {
        let disk = Told::at_rest().says(TREE, &real);
        assert!(isolated(start(&disk, TREE, TREE, TREE)), "the Worktree now leads to {what}");
    }
}

#[test]
fn a_folder_of_the_worktree_that_has_become_a_junction_out_of_it_is_refused() {
    let ui = format!(r"{TREE}\packages\ui");
    let to = [(format!(r"{PROJECT}\packages\ui"), "the same folder of the project"), (r"C:\Windows\System32".to_string(), "a folder of the system")];
    for (real, what) in to {
        let disk = Told::at_rest().says(&ui, &real);
        assert!(isolated(start(&disk, TREE, &ui, &ui)), "the folder for the work now leads to {what}");
    }
}

#[test]
fn a_drive_that_was_made_to_stand_for_another_folder_since_the_yes_is_refused_where_it_reaches_into_the_project() {
    let drive = r"S:\task-1";
    let before = Told::at_rest().says(drive, TREE);
    assert_eq!(start(&before, drive, drive, drive), Ok(()), "the drive stood for the folder that holds the Worktrees");
    let after = Told::at_rest().says(drive, &format!(r"{PROJECT}\src\task-1"));
    assert!(isolated(start(&after, drive, drive, drive)), "the same words now lead into the project");
}

#[test]
fn a_place_that_cannot_be_found_is_not_where_it_was() {
    let ui = format!(r"{TREE}\packages\ui");
    assert!(isolated(start(&Told::at_rest().lacks(TREE), TREE, TREE, TREE)), "the Worktree is gone");
    assert!(isolated(start(&Told::at_rest().lacks(PROJECT), TREE, TREE, TREE)), "the project's folder is gone, so nothing says that the Worktree is apart from it");
    assert!(isolated(start(&Told::at_rest().lacks(&ui), TREE, &ui, &ui)), "the folder for the work is gone");
}
