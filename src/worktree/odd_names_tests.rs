//! A task made, listed and archived in a project whose folder has a space and Cyrillic letters in its name and whose files have the marks of a shell in theirs (git prints such a path in
//! UTF-8, with the slashes of its own, and Windows takes it back as a folder); and, on Windows, a task that has a file held open by a program when it is archived (an editor holds a file of a
//! task it is in, and Windows does not let a held file go).

use super::*;
use crate::testkit::odd::{self, AWKWARD, Odd, PROJECT};

fn git_ok(dir: &Path, args: &[&str]) -> Option<()> {
    let said = odd::git(dir, args)?;
    assert!(said.status.success(), "{args:?}: {}", String::from_utf8_lossy(&said.stderr));
    Some(())
}

/// The project folder, a repository of one commit on `main` with two files whose names are odd, by the name that a project goes by (`canonical`); none where there is no git.
fn project(odd: &Odd) -> Option<PathBuf> {
    let dir = odd.project();
    git_ok(&dir, &["init", "-q", "-b", "main"])?;
    odd.file(&dir, "файл с пробелом.txt", "one\n");
    odd.awkward(&dir, "two\n");
    git_ok(&dir, &["add", "-A"])?;
    git_ok(&dir, &["commit", "-q", "-m", "first"])?;
    crate::os_fs::canonical(&dir).ok()
}

/// A task of the project, made the way `cursio worktree new` makes one (the files, and no setup).
#[cfg(windows)]
fn task(dir: &Path, name: &str) -> Made {
    let found = look(dir).unwrap_or_else(|why| panic!("the project is looked at: {why}"));
    let wanted = plan(&found, name, None, &Options::default()).unwrap_or_else(|why| panic!("a plan: {why}"));
    make(&wanted, false).unwrap_or_else(|why| panic!("the task is made: {why}"))
}

#[test]
fn a_task_is_made_listed_and_archived_in_a_project_whose_folder_has_a_space_and_cyrillic_letters() {
    let odd = Odd::new("worktree-odd");
    let Some(dir) = project(&odd) else { return };
    let found = look(&dir).unwrap();
    assert!(crate::os_fs::same_place(&found.top, &dir), "git says the project's top folder as {:?}", found.top);
    assert_eq!(found.branch.as_deref(), Some("main"));
    let wanted = plan(&found, "fix", None, &Options::default()).unwrap();
    assert_eq!(wanted.path, dir.parent().unwrap().join(format!("{PROJECT}-worktrees")).join("fix"), "next to the project, by the project's own name");
    let made = make(&wanted, false).unwrap();
    assert!(crate::os_fs::same_place(&made.path, &wanted.path), "{:?}", made.path);
    assert_eq!(made.branch, "cursio/fix");
    // A git of Windows turns the line ends of a checkout into CR LF (`core.autocrlf`): what is pinned here is the file by its name, and not the line end it was given.
    assert_eq!(std::fs::read_to_string(made.path.join("файл с пробелом.txt")).unwrap().replace("\r\n", "\n"), "one\n");
    assert_eq!(std::fs::read_to_string(made.path.join(AWKWARD)).unwrap().replace("\r\n", "\n"), "two\n");

    // What is listed, from the project and from the task itself.
    for from in [&dir, &made.path] {
        let listed = list(from).unwrap();
        assert_eq!(listed.len(), 2, "{listed:?}");
        assert_eq!((listed[0].origin, listed[1].origin), (Origin::Main, Origin::Task));
        assert!(crate::os_fs::same_place(&listed[0].path, &dir) && crate::os_fs::same_place(&listed[1].path, &made.path), "{listed:?}");
        assert_eq!((listed[1].name.as_str(), listed[1].branch.as_deref()), ("fix", Some("cursio/fix")));
    }
    let here = made_in(&made.path.join("a folder that is not there")).expect("a folder in a task is known for one");
    assert_eq!((here.name.as_str(), here.branch.as_deref()), ("fix", Some("cursio/fix")));
    assert!(crate::os_fs::same_place(&here.root, &made.path));

    // Looked at, then taken away: the folder goes, and the branch with it as nothing was done in it.
    let checked = archive(&dir, &made.path, Mode::Check).unwrap();
    assert!(!checked.removed && checked.kept.is_none() && !checked.state.at_risk(), "{checked:?}");
    let done = archive(&dir, &made.path, Mode::Remove).unwrap();
    assert!(done.removed && done.kept.is_none(), "{done:?}");
    assert!(!made.path.exists());
    assert_eq!(list(&dir).unwrap().len(), 1);
    assert_eq!(yes(&dir, &["show-ref", "--verify", "--quiet", "refs/heads/cursio/fix"]), !done.branch_deleted, "the branch is gone exactly when it was said to be: {done:?}");
}

#[cfg(windows)]
#[test]
fn a_task_that_has_a_file_held_open_is_kept_in_words_and_is_archived_when_the_file_is_let_go() {
    let odd = Odd::new("worktree-held");
    let Some(dir) = project(&odd) else { return };
    let made = task(&dir, "held");
    let file = made.path.join("файл с пробелом.txt");
    {
        let _held = odd::hold(&file);
        let kept = archive(&dir, &made.path, Mode::Remove);
        println!("archive of a task with a held file: {kept:?}");
        let kept = kept.unwrap_or_else(|why| panic!("a task that cannot be taken away is told in words, and no more: {why}"));
        assert!(!kept.removed, "a folder with a held file in it is not gone: {kept:?}");
        let why = kept.kept.clone().expect("and it says why it was kept");
        // Mended to the new fact (b2460): the line was git's own `failed to delete 'FOLDER': Invalid argument`, which it was only held not to be an os error; it is one plain line now.
        assert_eq!(why, HOLDS_A_FILE, "git says: failed to delete the folder, with the C library's number for a reason");
        let listed = list(&dir).unwrap();
        assert!(listed.iter().any(|entry| entry.origin == Origin::Task && crate::os_fs::same_place(&entry.path, &made.path)), "the task is still one of the project's: {listed:?}");
        assert!(std::fs::read_to_string(&file).unwrap_or_default().replace("\r\n", "\n") == "one\n", "the file that is held is as it was");
    }
    let state = archive(&dir, &made.path, Mode::Check).unwrap().state;
    println!("the state after: {state:?}");
    let done = archive(&dir, &made.path, Mode::Force).unwrap();
    assert!(done.removed, "{done:?}");
    assert!(!made.path.exists());
}
