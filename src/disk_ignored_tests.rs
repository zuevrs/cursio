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
