//! The person's home as the top of a project (a Thread that was started with no project chosen is there, and so is a clone of the dotfiles) and the folders that hold the home: the search, the
//! list of files and the look at what changed ask of it what one folder of it has, and never read all that the person keeps there (`too_wide_to_index`). The `@` of a Thread is in
//! `disk_wide_root_tests`.

use super::*;
use crate::testkit::scratch;
use std::process::Command;

/// The folders that were found large since this was last asked, taken out as the window takes them.
fn take_large() -> Vec<PathBuf> {
    with_large(std::mem::take)
}

#[test]
fn a_walk_of_the_home_and_of_the_folder_that_holds_it_is_not_made_and_a_folder_in_it_is_walked() {
    let _ = take_large();
    let above = scratch::fresh("home-top-walk");
    let home = above.join("person");
    for path in ["Mail/a.eml", "Photos/b.raw", "Projects/app/main.rs", "notes.txt"] {
        let at = home.join(path);
        std::fs::create_dir_all(at.parent().unwrap()).unwrap();
        std::fs::write(&at, "x\n").unwrap();
    }
    let time = Duration::from_secs(600);
    assert!(index_under(&home, &home, 50, time).is_empty(), "the home is not read for the names of what it holds");
    assert_eq!(take_large(), vec![home.clone()], "the window is told that it was not, once");
    assert!(index_under(&above, &home, 50, time).is_empty(), "nor is the folder that holds it");
    assert_eq!(take_large(), vec![above.clone()]);
    assert_eq!(index_under(&home.join("Projects/app"), &home, 50, time), vec!["main.rs".to_string()], "a folder in the home is a project's, and is read as it always was");
    assert!(take_large().is_empty(), "and nothing is said of it");
}

#[test]
fn what_git_is_asked_of_the_files_it_does_not_know_depends_on_whether_the_root_holds_the_home() {
    let home = Path::new("/Users/person");
    for root in ["/Users/person", "/Users", "/"] {
        assert_eq!(untracked_asked(Path::new(root), home), "--untracked-files=no", "{root:?} holds the home");
        let words = crate::project::list_words(Path::new(root), home);
        assert!(words.contains(&"--cached") && !words.contains(&"--others"), "{root:?}: what is tracked, and no walk for what is new: {words:?}");
    }
    let project = Path::new("/Users/person/Projects/app");
    assert_eq!(untracked_asked(project, home), "--untracked-files=normal");
    let words = crate::project::list_words(project, home);
    assert!(words.contains(&"--cached") && words.contains(&"--others"), "a project is listed with what is new in it: {words:?}");
}

/// A clone with one file that is tracked and changed and `clutter` files that git was not told of. None where there is no git.
fn clone_with_clutter(name: &str, clutter: usize) -> Option<PathBuf> {
    let git = git()?;
    let dir = scratch::fresh_project(name);
    let run = |args: &[&str]| {
        let mut command = Command::new(&git);
        crate::testkit::git::hermetic(&mut command).current_dir(&dir).args(["-c", "user.name=Test", "-c", "user.email=test@example.invalid"]).args(args);
        let done = command.output().unwrap();
        assert!(done.status.success(), "git {args:?}: {}", String::from_utf8_lossy(&done.stderr));
    };
    run(&["init", "-q", "."]);
    std::fs::write(dir.join("zshrc"), "one\n").unwrap();
    run(&["add", "zshrc"]);
    run(&["commit", "-q", "-m", "first"]);
    std::fs::write(dir.join("zshrc"), "two\n").unwrap();
    for number in 0..clutter {
        std::fs::write(dir.join(format!("keep{number}.dat")), "x").unwrap();
    }
    Some(dir)
}

#[test]
fn a_clone_rooted_in_the_home_lists_what_it_tracks_and_not_what_the_person_keeps_beside_it() {
    let Some(dir) = clone_with_clutter("home-top-status", 30) else {
        println!("SKIPPED: git is not here");
        return;
    };
    let at_home = status_under(&dir, &dir).unwrap();
    assert_eq!(at_home.iter().map(|change| change.path.as_str()).collect::<Vec<_>>(), ["zshrc"], "only what git tracks: {at_home:?}");
    let in_a_project = status_under(&dir, Path::new("/nonexistent/home")).unwrap();
    assert_eq!(in_a_project.len(), 31, "a project is asked for what is new in it, as it always was: {in_a_project:?}");
}
