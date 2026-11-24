//! A project that is a folder inside a working tree (b4014). Git names a file from the TOP of the tree, whatever folder it is run in (`gitops/subfolder_tests.rs`), so the name that the Changes view
//! holds of a file is joined to the top to find the file, and not to the folder of the project: a name joined to the project's folder is a file that is not there (`app/src/lib.rs` under `app`).

use super::*;
use crate::testkit::scratch::Scratch;

/// Runs git for the setup of a test, reading none of the settings of whoever runs it.
fn git(dir: &Path, args: &[&str]) {
    let mut command = std::process::Command::new(crate::disk::git().expect("git is here"));
    crate::testkit::git::hermetic(&mut command);
    let ran = command.current_dir(dir).args(["-c", "user.name=Test", "-c", "user.email=test@example.invalid"]).args(args).output().expect("git runs");
    assert!(ran.status.success(), "git {args:?}: {}", String::from_utf8_lossy(&ran.stderr));
}

#[test]
fn the_files_in_conflict_of_a_project_that_is_a_folder_inside_the_tree_are_found_by_the_names_that_git_gives() {
    let scratch = Scratch::new("ship-names");
    let repo = scratch.create().to_path_buf();
    let project = repo.join("app");
    std::fs::create_dir_all(project.join("src")).expect("the folders are made");
    std::fs::write(project.join("src").join("lib.rs"), "one\n").expect("a file is written");
    git(&repo, &["init", "-q"]);
    git(&repo, &["add", "-A"]);
    git(&repo, &["commit", "-q", "-m", "first"]);

    // Git says the file from the top of the tree, `app/src/lib.rs`, from the folder of the project as from the top.
    let conflict = gitops::File { path: "app/src/lib.rs".into(), conflict: Some(gitops::Conflict::BothModified), ..gitops::File::default() };
    let status = gitops::Status { files: vec![conflict], ..gitops::Status::default() };
    // Nothing of a conflict is left in the file: it is settled, and it is found by that name.
    assert_eq!(settled_in(&Place::Here, &project, &status), ["app/src/lib.rs"], "the file that git names is a file of the tree");
    // A marker in it is a conflict that is not settled.
    std::fs::write(project.join("src").join("lib.rs"), "<<<<<<< HEAD\none\n=======\ntwo\n>>>>>>> topic\n").expect("a file is written");
    assert!(settled_in(&Place::Here, &project, &status).is_empty(), "a file with a marker in it is not settled");
}
