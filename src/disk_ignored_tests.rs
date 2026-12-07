//! The files that git leaves out, listed when the person asked for them (`disk::list_with`, the key `show_ignored_files`): the listing of a folder without them is what `list` always gave,
//! with them it has what the ignore files leave out too, and neither has `.git` or `.DS_Store`. What the tree of the Files panel does with the choice is in `files::ignored_tests`.

use super::*;

fn names(listing: &Listing) -> Vec<&str> {
    listing.entries.iter().map(|entry| entry.name.as_str()).collect()
}

/// A folder with `.gitignore` that leaves out a folder, a kind of file and one file, and with what is never listed.
fn a_folder_with_ignored_files(name: &str) -> PathBuf {
    let dir = crate::atomic_file::kit::folder(name);
    std::fs::write(dir.join(".gitignore"), "target/\n*.log\nsecret.txt\n").unwrap();
    for folder in ["src", "target", ".git"] {
        std::fs::create_dir_all(dir.join(folder)).unwrap();
    }
    for file in ["a.rs", "build.log", "secret.txt", ".DS_Store"] {
        std::fs::write(dir.join(file), "x").unwrap();
    }
    dir
}

#[test]
fn a_folder_lists_what_git_leaves_out_only_when_asked_and_never_its_own_files() {
    let dir = a_folder_with_ignored_files("disk-ignored-list");
    let without = list(&dir);
    assert_eq!(names(&without), ["src", ".gitignore", "a.rs"], "what the ignore files leave out is left out, as it always was");
    assert_eq!(without, list_with(&dir, false), "`list` is the listing that leaves them out");
    let with = list_with(&dir, true);
    assert_eq!(names(&with), ["src", "target", ".gitignore", "a.rs", "build.log", "secret.txt"], "folders first, then files by name, with the ignored ones among them");
    assert!(!names(&with).contains(&".git") && !names(&with).contains(&".DS_Store"), "git's own folder and the Finder's file are never listed: {:?}", names(&with));
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn what_the_lines_leave_out_is_marked_when_it_is_listed_and_nothing_else_is() {
    let dir = a_folder_with_ignored_files("disk-ignored-marked");
    let marked: Vec<(String, bool)> = list_with(&dir, true).entries.iter().map(|entry| (entry.name.clone(), entry.ignored)).collect();
    assert_eq!(
        marked,
        [("src", false), ("target", true), (".gitignore", false), ("a.rs", false), ("build.log", true), ("secret.txt", true)].map(|(name, ignored)| (name.to_string(), ignored)),
        "the folder, the kind of file and the one file that the lines name are marked, and the others are not"
    );
    assert!(list(&dir).entries.iter().all(|entry| !entry.ignored), "a listing that leaves them out has none of them to mark");
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn everything_in_a_folder_that_is_left_out_is_marked_with_it_whatever_its_own_names_are() {
    let dir = a_folder_with_ignored_files("disk-ignored-inside");
    std::fs::create_dir_all(dir.join("target/debug")).unwrap();
    std::fs::write(dir.join("target/CACHEDIR.TAG"), "x").unwrap();
    std::fs::write(dir.join("target/debug/app"), "x").unwrap();
    let inside = list_with(&dir.join("target"), true);
    assert_eq!(names(&inside), ["debug", "CACHEDIR.TAG"]);
    assert!(inside.entries.iter().all(|entry| entry.ignored), "what a folder that is left out holds is left out with it: {:?}", inside.entries);
    let deeper = list_with(&dir.join("target/debug"), true);
    assert_eq!(names(&deeper), ["app"]);
    assert!(deeper.entries.iter().all(|entry| entry.ignored), "and so is what is in a folder of it");
    assert!(list_with(&dir.join("src"), true).entries.iter().all(|entry| !entry.ignored), "a folder that is not left out marks nothing");
    // With such things left out, the listing of a folder that is reached all the same is what it always was: its own names are what the lines are asked of.
    assert_eq!(names(&list_with(&dir.join("target"), false)), ["debug", "CACHEDIR.TAG"]);
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn a_folder_with_no_repository_over_it_has_none_that_git_would_leave_out() {
    let dir = crate::atomic_file::kit::folder("disk-ignored-no-repository");
    // A temporary folder that a machine keeps inside a repository has one over it, and nothing is shown by it.
    if dir.ancestors().any(|folder| folder.join(".git").exists()) {
        let _ = std::fs::remove_dir_all(&dir);
        return;
    }
    std::fs::write(dir.join(".gitignore"), "build/\n").unwrap();
    std::fs::create_dir_all(dir.join("build")).unwrap();
    std::fs::write(dir.join("build/out.o"), "x").unwrap();
    let listed = list_with(&dir.join("build"), true);
    assert_eq!(names(&listed), ["out.o"]);
    assert!(listed.entries.iter().all(|entry| !entry.ignored), "no repository, no folder that git leaves out: {:?}", listed.entries);
    let _ = std::fs::remove_dir_all(&dir);
}
