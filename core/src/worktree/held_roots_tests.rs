//! A failed setup stays tied to its own Worktree where the same names are spelled in more than one way and two projects go by one name: `one\Тест проект` and `two\ТЕСТ ПРОЕКТ` under one root,
//! or `C:\Work\App` and `D:\work\app` (`halt::held`). Each project holds a making of its own with the same words, the same task and the same branch, and what is asked is that a record is read back
//! whole from its own folder of git's and from no other, that a folder of the same name on another root is never taken for its Worktree, that a Retry that is refused runs nothing anywhere, that a
//! step that ends again, or a run that was stopped and ends late, changes no more than its own record, that Cancel lets go of its own record and of nothing else, and that a Worktree that git left is
//! gone on in for its own project whatever the case of the folder. The trees are laid out from files alone, as git lays them out (git's folder for the Worktree with its `gitdir`, and the `.git` file
//! of the Worktree that names it back), so that no git, no shell and no package manager runs here: the setup line is data, and a line that was run would leave a file called `ran.txt`. The tests are
//! the same on every system; where the system does not tell a capital letter from a small one the folders are also spelled in capitals, in small letters, with `/`, with a `\` at the end and in the
//! long spelling that `canonicalize` gives.

use super::halt::held::{self, Held, Kind, Step};
use super::halt::{Drift, Stage, retry, same_place, same_registration};
use super::*;
use crate::testkit::odd::{Odd, PROJECT};
use std::collections::BTreeMap;
use std::time::Duration;

/// The line that a record carries as the setup that failed: a line that was run would leave `ran.txt` in the folder it ran in.
pub(super) const RAN: &str = "echo ran > ran.txt";

/// What is under a folder: each folder, and each file with what it holds, by its path from there.
pub(super) type Look = BTreeMap<String, Option<Vec<u8>>>;

/// A project with the Worktree of one task, as git lays them out on the disk.
pub(super) struct Tree {
    /// The project: the first worktree of the repository.
    pub(super) main: PathBuf,
    /// The folder of the Worktree, beside the project, in `<project>-worktrees`.
    pub(super) folder: PathBuf,
    /// Git's folder for the Worktree, in the project's own `.git`: where the record is kept.
    pub(super) admin: PathBuf,
}

pub(super) fn text(path: &Path) -> String {
    path.to_string_lossy().into_owned()
}

/// A path as git writes it into its own files: with `/` between the names, on every system.
pub(super) fn as_git_writes(path: &Path) -> String {
    text(path).replace('\\', "/")
}

/// The folder of the Worktree as git leaves it: its `.git` file names git's folder for it, and git's folder names that file back (`gitdir`).
pub(super) fn lay_folder(tree: &Tree) {
    fs::create_dir_all(&tree.folder).unwrap();
    fs::write(tree.folder.join(".git"), format!("gitdir: {}\n", as_git_writes(&tree.admin))).unwrap();
    fs::write(tree.admin.join("gitdir"), format!("{}\n", as_git_writes(&tree.folder.join(".git")))).unwrap();
}

/// A project called `project` under `root/under`, with the Worktree of the task `name` beside it (`lay_folder`).
fn lay_tree(root: &Path, under: &str, project: &str, name: &str) -> Tree {
    let main = root.join(under).join(project);
    let admin = main.join(".git").join("worktrees").join(name);
    let folder = root.join(under).join(format!("{project}-worktrees")).join(name);
    fs::create_dir_all(&admin).unwrap();
    let tree = Tree { main, folder, admin };
    lay_folder(&tree);
    tree
}

/// The folder of a test as the system names it, so that what is laid out under it is read back by the name it was made with.
pub(super) fn root_of(odd: &Odd) -> PathBuf {
    crate::os_fs::canonical(odd.path()).unwrap_or_else(|_| odd.path().to_path_buf())
}

/// Two projects of one name, the second on another root and in capitals (`one\Тест проект с пробелом` and `two\ТЕСТ ПРОЕКТ С ПРОБЕЛОМ`), each with the Worktree of the task `fix`.
pub(super) fn trees(root: &Path) -> (Tree, Tree) {
    (lay_tree(root, "one", PROJECT, "fix"), lay_tree(root, "two", &PROJECT.to_uppercase(), "fix"))
}

/// The making of the task `fix` in `tree` that stopped at its setup, as it is kept: the same words, task, branch and commit whatever the tree, and the step that failed with the line that would run it
/// again.
pub(super) fn failed_setup(tree: &Tree) -> Held {
    Held {
        version: 1,
        kind: Kind::Setup,
        at: 1_700_000_000,
        said: "fix the build".to_string(),
        raw: "  fix the build".to_string(),
        files: vec!["notes.md".to_string()],
        name: "fix".to_string(),
        branch: "cursio/fix".to_string(),
        start: "new".to_string(),
        base: "main".to_string(),
        base_commit: "1111111".to_string(),
        path: text(&tree.folder),
        main: text(&tree.main),
        top: text(&tree.main),
        head: "2222222".to_string(),
        after_ms: 3000,
        steps: vec![Step { stage: "setup".to_string(), command: RAN.to_string(), why: "exited with code 1".to_string(), log: text(&tree.admin.join("cursio-setup.log")) }],
        ..Held::default()
    }
}

/// The project as the window looks at it now, with its first worktree at `main`.
pub(super) fn project_at(main: &Path) -> Project {
    Project {
        top: main.to_path_buf(),
        main: main.to_path_buf(),
        branch: Some("main".to_string()),
        branches: vec!["main".to_string()],
        remote_branches: Vec::new(),
        in_use: vec!["main".to_string()],
        carry: Vec::new(),
        caches: Vec::new(),
        include_folders: Vec::new(),
        cow: None,
        setup: Some(RAN.to_string()),
        trouble: None,
        unborn: false,
    }
}

/// The ways a folder is written where the system does not tell a capital letter from a small one: as it is, in capitals, in small letters, with `/` between the names, with a `\` at its end and in the
/// long spelling that `canonicalize` gives. A system that tells letters apart has the one spelling that is its own.
pub(super) fn spelled(folder: &Path) -> Vec<(&'static str, PathBuf)> {
    let native = text(folder);
    let mut all = vec![("as it is", folder.to_path_buf())];
    if cfg!(windows) {
        all.push(("in capitals", PathBuf::from(native.to_uppercase())));
        all.push(("in small letters", PathBuf::from(native.to_lowercase())));
        all.push(("with / between the names", PathBuf::from(native.replace('\\', "/"))));
        all.push(("with a \\ at its end", PathBuf::from(format!("{native}\\"))));
        all.push(("in the long spelling", PathBuf::from(format!(r"\\?\{native}"))));
    }
    all
}

/// What is under `folder`, so that two looks are equal where nothing was made, written or taken away between them.
pub(super) fn snapshot(folder: &Path) -> Look {
    fn walk(root: &Path, folder: &Path, into: &mut Look) {
        for entry in fs::read_dir(folder).unwrap() {
            let path = entry.unwrap().path();
            let name = text(path.strip_prefix(root).unwrap()).replace('\\', "/");
            if path.is_dir() {
                into.insert(name, None);
                walk(root, &path, into);
            } else {
                into.insert(name, Some(fs::read(&path).unwrap()));
            }
        }
    }
    let mut all = Look::new();
    walk(folder, folder, &mut all);
    all
}

/// Whether a file called `ran.txt` is anywhere under `folder`: the sign that a setup line was run in some folder.
pub(super) fn ran_anywhere(folder: &Path) -> bool {
    snapshot(folder).keys().any(|name| name == "ran.txt" || name.ends_with("/ran.txt"))
}

#[test]
fn two_projects_of_one_name_each_keep_their_own_failed_setup_whole_and_in_no_other_folder() {
    let odd = Odd::new("held-roots");
    let root = root_of(&odd);
    let (one, two) = trees(&root);
    let (kept_one, kept_two) = (failed_setup(&one), failed_setup(&two));
    kept_one.store(&one.admin).expect("git's folder of the first Worktree takes its record");
    kept_two.store(&two.admin).expect("git's folder of the second Worktree takes its record");

    // A window that is opened again reads each record back as it was kept, by whatever spelling of git's folder it goes there.
    for (tree, kept) in [(&one, &kept_one), (&two, &kept_two)] {
        for (how, admin) in spelled(&tree.admin) {
            assert_eq!(Held::read(&admin).as_ref(), Some(kept), "git's folder spelled {how}: {}", admin.display());
        }
    }
    // The two say the same of the making (the words, the task, the branch, the commit and the line) and differ in their places: it is the folder that says whose record it is.
    let alike = |held: &Held| Held { path: String::new(), main: String::new(), top: String::new(), steps: Vec::new(), ..held.clone() };
    assert_eq!(alike(&kept_one), alike(&kept_two));
    assert_eq!(kept_one.steps[0].command, kept_two.steps[0].command);
    assert_ne!((&kept_one.path, &kept_one.main), (&kept_two.path, &kept_two.main));
    assert_ne!(Held::read(&one.admin), Held::read(&two.admin));
    // Keeping them wrote the two records and nothing else, and ran nothing.
    let written: Vec<String> = snapshot(&root).into_keys().filter(|name| name.ends_with("cursio-making")).collect();
    assert_eq!(written.len(), 2, "{written:?}");
    assert!(!ran_anywhere(&root));
}

#[test]
fn a_retry_that_finds_its_folder_or_its_checkout_gone_or_has_no_step_to_run_runs_nothing_anywhere() {
    let odd = Odd::new("held-refused");
    let root = root_of(&odd);
    let (one, two) = trees(&root);
    let kept_one = failed_setup(&one);
    kept_one.store(&one.admin).unwrap();
    failed_setup(&two).store(&two.admin).unwrap();
    let stop = Stop::default();
    let namesake = snapshot(&root.join("two"));

    // The folder of the first Worktree is gone (git keeps its own folder, and the record in it): the folder of the same task name beside the other project stands, and is not the one to run in.
    fs::remove_dir_all(&one.folder).unwrap();
    let before = snapshot(&root);
    for (how, folder) in spelled(&one.folder) {
        let seal = Held { path: text(&folder), ..kept_one.clone() }.seal_of(&one.admin, RAN);
        assert_eq!(retry(&seal, Stage::Setup, None, &stop).err(), Some(Drift::Folder), "the record spells the folder {how}");
    }
    assert_eq!(snapshot(&root), before, "a Retry that was refused made, wrote and took away nothing");

    // The folder stands again, and the checkout that the person was in when the step failed is gone: nothing is run in the folder.
    lay_folder(&one);
    let before = snapshot(&root);
    let gone = root.join("one").join("a checkout that is gone");
    for (how, folder) in spelled(&one.folder) {
        let seal = Held { path: text(&folder), top: text(&gone), ..kept_one.clone() }.seal_of(&one.admin, RAN);
        assert_eq!(retry(&seal, Stage::Setup, None, &stop).err(), Some(Drift::Project), "the record spells the folder {how}");
    }
    // A step of git's has nothing to run again, whatever stands.
    let seal = kept_one.seal_of(&one.admin, RAN);
    assert_eq!(retry(&seal, Stage::Git, None, &stop).err(), Some(Drift::NoStep));

    assert_eq!(snapshot(&root), before, "none of them made, wrote or took away anything");
    assert_eq!(snapshot(&root.join("two")), namesake, "the folders of the other project stand as they did");
    assert!(!ran_anywhere(&root), "a refused Retry runs nothing, in no folder");
}

#[test]
fn a_step_that_ends_again_changes_its_own_record_only_and_a_stopped_run_changes_nothing() {
    let odd = Odd::new("held-ended");
    let root = root_of(&odd);
    let (one, two) = trees(&root);
    let first = failed_setup(&one);
    first.store(&one.admin).unwrap();
    failed_setup(&two).store(&two.admin).unwrap();
    let namesake = snapshot(&root.join("two"));
    let log = one.admin.join("cursio-setup.log");
    let file = || fs::read(held::file_in(&one.admin)).unwrap();
    let kept = file();

    // A run that was stopped and ended later (the exit of the first run, after Cancel), a step that has nothing to say, and a step that did not fail say nothing new: the record is as it was, byte for byte.
    let failed_again = Setup::Failed { command: RAN.to_string(), why: "exited with code 3".to_string(), log: log.clone() };
    Held::after_retry(&one.admin, Stage::Setup, &Setup::Stopped { command: RAN.to_string(), log: log.clone() }, Duration::from_secs(9));
    Held::after_retry(&one.admin, Stage::Setup, &Setup::Nothing, Duration::from_secs(9));
    Held::after_retry(&one.admin, Stage::Own, &failed_again, Duration::from_secs(9));
    assert_eq!(file(), kept, "a stopped run, a step with nothing and a step that was not among those that failed change nothing");

    // The step ends badly again: it says what it said this time, and the making is the same one (the words, the files, the task, the folders, the commit and the line are as they were held).
    Held::after_retry(&one.admin, Stage::Setup, &failed_again, Duration::from_secs(5));
    let again = Held::read(&one.admin).expect("still held");
    assert_eq!(again.steps.len(), 1);
    assert_eq!((again.steps[0].why.as_str(), again.after_ms), ("exited with code 3", 5000));
    assert_eq!(Held { steps: first.steps.clone(), after_ms: first.after_ms, ..again }, first);

    // The step ends well: it is no more among those that failed, and the making is still the one that was held.
    Held::after_retry(&one.admin, Stage::Setup, &Setup::Done { command: RAN.to_string(), log }, Duration::from_secs(2));
    let done = Held::read(&one.admin).expect("held until the Thread goes on in the Worktree");
    assert!(done.steps.is_empty());
    assert_eq!(Held { steps: first.steps.clone(), after_ms: first.after_ms, ..done }, first);

    // A making that was never kept is not made one now, and the other project's record was not touched.
    let bare = root.join("bare");
    fs::create_dir_all(&bare).unwrap();
    Held::after_retry(&bare, Stage::Setup, &failed_again, Duration::from_secs(1));
    assert!(!held::file_in(&bare).exists());
    assert_eq!(snapshot(&root.join("two")), namesake);
    assert!(!ran_anywhere(&root));
}

#[test]
fn cancel_lets_go_of_its_own_record_by_any_spelling_of_the_folder_and_leaves_every_folder_where_it_is() {
    let odd = Odd::new("held-cancel");
    let root = root_of(&odd);
    let (one, two) = trees(&root);
    let bare = snapshot(&root);
    let (kept_one, kept_two) = (failed_setup(&one), failed_setup(&two));
    kept_two.store(&two.admin).unwrap();

    for (how, folder) in spelled(&one.folder) {
        kept_one.store(&one.admin).unwrap();
        Held::forget_at(&folder);
        assert_eq!(Held::read(&one.admin), None, "the Worktree is named {how}: its record is let go of");
        assert_eq!(Held::read(&two.admin).as_ref(), Some(&kept_two), "the record of the same task of the other project is not");
    }
    // Where no record is kept there is nothing to let go of, and it is no fault.
    Held::forget(&one.admin);
    Held::forget_at(&one.folder);
    Held::forget_at(&two.folder);
    assert_eq!(Held::read(&two.admin), None);
    assert_eq!(snapshot(&root), bare, "Cancel took away records and nothing else: every folder and every file stands as it did");
}

#[test]
fn a_folder_is_the_worktree_of_its_own_gits_folder_in_any_spelling_and_never_of_a_namesake_on_another_root() {
    let odd = Odd::new("held-registration");
    let root = root_of(&odd);
    let (one, two) = trees(&root);
    for (how, folder) in spelled(&one.folder) {
        assert!(same_registration(&one.admin, &folder), "the folder spelled {how} is the Worktree that git keeps in its folder");
    }
    for (how, admin) in spelled(&one.admin) {
        assert!(same_registration(&admin, &one.folder), "git's folder spelled {how} names the folder back");
    }
    // The folders of the other project are of one name with these (the same task, the project in capitals) and are not them.
    assert!(!same_registration(&one.admin, &two.folder));
    assert!(!same_registration(&two.admin, &one.folder));

    // The folder was replaced by another Worktree of the same task name: its `.git` file names the other's folder, though git still lists its place.
    let own = fs::read_to_string(one.folder.join(".git")).unwrap();
    fs::write(one.folder.join(".git"), format!("gitdir: {}\n", as_git_writes(&two.admin))).unwrap();
    assert!(!same_registration(&one.admin, &one.folder), "it is not the Worktree that was made");
    assert!(!same_registration(&two.admin, &one.folder), "and it is not the other's either: that one names its own folder");
    fs::write(one.folder.join(".git"), own).unwrap();
    assert!(same_registration(&one.admin, &one.folder), "put back, it stands again");

    // Git's folder was made again for another folder: the way back does not name this one.
    let back = fs::read_to_string(one.admin.join("gitdir")).unwrap();
    fs::write(one.admin.join("gitdir"), format!("{}\n", as_git_writes(&two.folder.join(".git")))).unwrap();
    assert!(!same_registration(&one.admin, &one.folder));
    fs::write(one.admin.join("gitdir"), back).unwrap();
    assert!(same_registration(&one.admin, &one.folder));
}

#[test]
fn a_worktree_that_git_left_is_gone_on_in_for_its_own_project_in_any_spelling_and_never_for_a_namesake() {
    let odd = Odd::new("held-left");
    let root = root_of(&odd);
    let (one, two) = trees(&root);
    // What is not the project: the same name on another root (in every spelling), a folder that begins as its name does, the folder that holds it and a folder in it.
    let mut others = vec![("a folder that begins as it does", PathBuf::from(format!("{}-2", text(&one.main)))), ("the folder that holds it", root.join("one")), ("a folder in it", one.main.join("sub"))];
    others.extend(spelled(&two.main).into_iter().map(|(_, other)| ("the project of the same name on another root", other)));

    // The record spells the project one way and the project is looked at another way when the window is opened again (its folder was renamed in its case, or is reached by another spelling).
    for (held_how, held_main) in spelled(&one.main) {
        let kept = Held { kind: Kind::Git, problem: "the hook of the project failed".to_string(), steps: Vec::new(), main: text(&held_main), top: text(&held_main), ..failed_setup(&one) };
        for (now_how, now_main) in spelled(&one.main) {
            let left = kept.leftover(&one.admin, &project_at(&now_main));
            assert!(left.is_of(&project_at(&now_main)), "the record spells the project {held_how} and it is looked at {now_how}: it is one project");
        }
        for (what, other) in &others {
            let left = kept.leftover(&one.admin, &project_at(other));
            assert!(!left.is_of(&project_at(other)), "{what} ({}) is another project, whichever way the record spells its own ({held_how})", other.display());
        }
    }
    if cfg!(windows) {
        // The letters of a path say less than its place does: the folder in capitals is another path by its letters (what `==` tells) and one place by its words.
        let capitals = PathBuf::from(text(&one.main).to_uppercase());
        assert_ne!(capitals, one.main);
        assert!(same_place(&capitals, &one.main));
    }
}
