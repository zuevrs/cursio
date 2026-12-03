//! What `tree_of` reads of a folder that may be a copy of a skill (b4886): no more than the library keeps in a skill. It said so, and held the number of files only, to `MAX_ITEMS` (ten times what a skill may
//! have), and read each file whole, so the folder of a person's own that sat where a skill's link would stand was read into memory at its own size for every look at the skill's state.

use super::*;
use crate::library::{MAX_SKILL_BYTES, MAX_SKILL_FILES};
use crate::testkit::scratch::Scratch;

fn folder_with(name: &str, files: usize, each: usize) -> (Scratch, PathBuf) {
    let root = Scratch::new(name);
    let dir = root.create().join("skill");
    std::fs::create_dir_all(&dir).unwrap();
    for number in 0..files {
        std::fs::write(dir.join(format!("f{number:04}.txt")), vec![b'x'; each]).unwrap();
    }
    (root, dir)
}

#[test]
fn a_folder_of_as_many_files_as_the_library_keeps_is_read_and_one_file_more_is_not() {
    let (_root, dir) = folder_with("tree-files", MAX_SKILL_FILES, 3);
    let whole = tree_of(&dir).expect("the most files that a skill may have");
    assert_eq!(whole.len(), MAX_SKILL_FILES);
    assert!(whole.values().all(|bytes| bytes == b"xxx"));
    std::fs::write(dir.join("one-more.txt"), b"x").unwrap();
    assert!(tree_of(&dir).is_none(), "{} files are more than a skill may have", MAX_SKILL_FILES + 1);
}

#[test]
fn a_folder_over_the_bytes_the_library_keeps_is_not_read_and_one_at_the_most_is() {
    let (_root, dir) = folder_with("tree-bytes", 0, 0);
    // A hole that weighs what a skill may is read; one byte more, and the size alone says no, before any byte of it is read.
    let big = dir.join("big.bin");
    std::fs::write(&big, b"x").unwrap();
    std::fs::OpenOptions::new().write(true).open(&big).unwrap().set_len(MAX_SKILL_BYTES).unwrap();
    let kept = tree_of(&dir).expect("a folder of the most bytes that a skill may have");
    assert_eq!(kept[Path::new("big.bin")].len() as u64, MAX_SKILL_BYTES);
    std::fs::OpenOptions::new().write(true).open(&big).unwrap().set_len(MAX_SKILL_BYTES + 1).unwrap();
    assert!(tree_of(&dir).is_none(), "a byte over is more than a skill may weigh");
    // The same in two files, neither over the most alone.
    std::fs::OpenOptions::new().write(true).open(&big).unwrap().set_len(MAX_SKILL_BYTES / 2 + 1).unwrap();
    std::fs::write(dir.join("other.bin"), b"y").unwrap();
    std::fs::OpenOptions::new().write(true).open(dir.join("other.bin")).unwrap().set_len(MAX_SKILL_BYTES / 2 + 1).unwrap();
    assert!(tree_of(&dir).is_none(), "the weight of all of the files is held, not each");
}

#[test]
fn a_folder_that_is_over_what_a_skill_keeps_is_the_persons_own_and_not_a_copy_that_may_be_taken_away() {
    // The folder carries the mark of a copy and has the library's files, and many more: it is more than a copy, so it is not told for one.
    let root = Scratch::new("tree-own");
    root.create();
    let library = Library::at(root.join("lib"));
    library.add_skill("pdf", "Make a PDF", "Step one", false).unwrap();
    let target = library.skill_dir("pdf");
    let link = root.join("agent-skills-pdf");
    crate::library::copy_tree(&target, &link).unwrap();
    assert_eq!(copied(&link, &target), Copied::Same, "a copy of the library's folder is a copy");
    for number in 0..=MAX_SKILL_FILES {
        std::fs::write(link.join(format!("extra{number:04}.txt")), b"x").unwrap();
    }
    assert_eq!(copied(&link, &target), Copied::NotOurs, "what holds more than a skill may is the person's own, and is left where it is");
}
