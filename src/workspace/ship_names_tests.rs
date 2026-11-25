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

#[test]
fn the_name_of_a_file_is_said_from_the_project_when_the_project_is_a_folder_inside_the_tree() {
    // Git says `app/src/lib.rs`; the project is `app`, so the row says `src/lib.rs`.
    assert_eq!(from_project("app/", "app/src/lib.rs"), "src/lib.rs");
    assert_eq!(from_project("app/", "app/new/"), "new/", "a folder that is new keeps its slash");
    assert_eq!(from_project("app/src/", "app/src/lib.rs"), "lib.rs", "two folders in");
    // A file of the tree that is not in the project is said as git says it from a folder: up, and over.
    assert_eq!(from_project("app/", "docs/a.md"), "../docs/a.md");
    assert_eq!(from_project("app/src/", "app/Cargo.toml"), "../Cargo.toml");
    assert_eq!(from_project("app/src/", "other/x.rs"), "../../other/x.rs");
    // A project that is the top of the tree has the names that git gives.
    assert_eq!(from_project("", "src/lib.rs"), "src/lib.rs");
    // The project's own folder, as a folder that is new, is a dot, as git says it.
    assert_eq!(from_project("app/", "app/"), "./");
}

#[test]
fn the_row_of_a_file_has_its_folders_and_its_name_from_the_project() {
    assert_eq!(shown_name("app/", "app/src/lib.rs"), ("src/".to_string(), "lib.rs".to_string()));
    assert_eq!(shown_name("app/", "app/lib.rs"), (String::new(), "lib.rs".to_string()), "a file at the root of the project has no folders");
    assert_eq!(shown_name("app/", "app/new/"), (String::new(), "new/".to_string()), "a new folder at the root of the project");
    assert_eq!(shown_name("", "src/a/lib.rs"), ("src/a/".to_string(), "lib.rs".to_string()), "the top of the tree: as it was");
}

#[test]
fn the_prefix_of_a_project_is_the_way_from_the_top_of_the_tree_to_its_folder_and_is_read_for_the_project_it_was_read_for() {
    let scratch = Scratch::new("ship-prefix");
    let repo = scratch.create().to_path_buf();
    let deep = repo.join("app").join("src");
    std::fs::create_dir_all(&deep).expect("the folders are made");
    std::fs::write(deep.join("lib.rs"), "one\n").expect("a file is written");
    git(&repo, &["init", "-q"]);
    assert_eq!(prefix_of(&repo), "", "the top has none");
    assert_eq!(prefix_of(&repo.join("app")), "app/");
    assert_eq!(prefix_of(&deep), "app/src/");
    // The Changes view keeps it beside what it read, and a name is said by the prefix of the project that the list is of.
    let ship = Ship { prefix: Some((repo.join("app"), "app/".to_string())), ..Ship::default() };
    assert_eq!(ship.prefix_for(&repo.join("app")), "app/");
    assert_eq!(ship.prefix_for(&repo), "", "another project has no part in it");
}
