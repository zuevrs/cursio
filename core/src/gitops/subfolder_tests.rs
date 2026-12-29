//! A project that is a folder of a bigger repository (b3921). Git names a file from the top of the repository, in `status` and in a diff, whatever folder it is run in, and the paths that `stage`, `unstage`,
//! `discard` and a diff of one file are given are read from the top as well (`spec`, `:(top,literal)`): the name that a listing gives is the name that the next call takes, from the project's folder as from the top.

use super::tests::Place;
use super::*;
use std::fs;

/// The three words of who made a commit: a machine that runs the tests has none of its own.
const WHO: [&str; 4] = ["-c", "user.name=Proof", "-c", "user.email=proof@example.com"];

fn strings(paths: &[&str]) -> Vec<String> {
    paths.iter().map(|path| path.to_string()).collect()
}

fn file<'a>(status: &'a Status, path: &str) -> &'a File {
    status.files.iter().find(|file| file.path == path).unwrap_or_else(|| panic!("{path} is not in {:?}", status.files))
}

#[test]
fn from_the_folder_of_a_project_inside_a_bigger_repository_the_names_that_status_gives_are_the_names_the_next_call_takes() {
    let Some(place) = Place::new("subfolder") else { return };
    let repo = place.repo("big");
    place.write(&repo, "app/src/lib.rs", "one\n");
    place.write(&repo, "other/notes.txt", "notes\n");
    place.git(&repo, &["add", "-A"]);
    let mut commit = WHO.to_vec();
    commit.extend(["commit", "-q", "-m", "first"]);
    place.git(&repo, &commit);

    // The project is the folder `app`; a file of it and a file outside it have changed, and a new file is in it.
    let project = repo.join("app");
    place.write(&repo, "app/src/lib.rs", "one\ntwo\n");
    place.write(&repo, "other/notes.txt", "notes\nmore\n");
    place.write(&repo, "app/src/new.rs", "new\n");

    let said = status(&project).unwrap();
    let mut names: Vec<&str> = said.files.iter().map(|file| file.path.as_str()).collect();
    names.sort();
    assert_eq!(names, ["app/src/lib.rs", "app/src/new.rs", "other/notes.txt"], "git names the files from the top of the repository, from the project's folder too");

    // The name that the listing gives goes round: staged, shown staged, taken out, and thrown away.
    stage(&project, &strings(&["app/src/lib.rs", "app/src/new.rs"])).unwrap();
    let staged = status(&project).unwrap();
    assert_eq!(file(&staged, "app/src/lib.rs").index, Some(Kind::Modified));
    assert_eq!(file(&staged, "app/src/new.rs").index, Some(Kind::Added));
    assert_eq!(file(&staged, "other/notes.txt").index, None, "what was not named is not staged");
    let diff = diff_text(&project, "app/src/lib.rs", Scope::Staged).unwrap();
    assert!(diff.contains("+two"), "the diff of the file by the name the listing gave: {diff}");

    unstage(&project, &strings(&["app/src/lib.rs", "app/src/new.rs"])).unwrap();
    let unstaged = status(&project).unwrap();
    assert_eq!(file(&unstaged, "app/src/lib.rs").worktree, Some(Kind::Modified));
    assert!(file(&unstaged, "app/src/new.rs").untracked);
    assert!(diff_text(&project, "app/src/lib.rs", Scope::Unstaged).unwrap().contains("+two"));

    discard(&project, &strings(&["app/src/lib.rs"]), true).unwrap();
    assert_eq!(fs::read_to_string(project.join("src/lib.rs")).unwrap(), "one\n", "the file is as it was committed");
    assert_eq!(fs::read_to_string(repo.join("other/notes.txt")).unwrap(), "notes\nmore\n", "a file outside the project is not touched");

    // A name from the project's folder is not the name of anything from the top: git is asked for `src/lib.rs` of the repository, which is not there.
    place.write(&repo, "app/src/lib.rs", "one\nthree\n");
    assert!(matches!(stage(&project, &strings(&["src/lib.rs"])), Err(Error::Failed { .. })), "a name from the folder is not one that the listings give");
    assert_eq!(file(&status(&project).unwrap(), "app/src/lib.rs").index, None, "and nothing was staged by it");
}
