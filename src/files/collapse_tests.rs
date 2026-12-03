//! The tool of the head that shuts every folder of the tree (b5191, Cursor's "Collapse all folders"): what the tree keeps of each folder it shuts, and what a line of a chain does when it is opened again.

use super::compact_tests::{chain, names};
use super::*;
use std::fs;

#[test]
fn shutting_every_folder_keeps_the_root_and_what_each_had_and_a_line_opened_again_opens_the_chain_before_it() {
    let scratch = chain("compact-collapse");
    let dir = scratch.to_path_buf();
    let mut tree = Tree::new(dir.clone());
    tree.toggle(&dir.join("a"));
    assert!(tree.collapse_all());
    assert!(!tree.collapse_all(), "only the root was open");
    assert_eq!(names(&tree.rows()), ["a/b/c/", "z.txt"], "the chain is still one line: what each folder had is kept");
    assert_eq!(tree.wanted(), std::slice::from_ref(&dir));
    // The line is opened again: the folders before it in the chain are open too, so that they are read again while it is looked at.
    tree.toggle(&dir.join("a/b/c"));
    assert!(tree.is_open(&dir.join("a")) && tree.is_open(&dir.join("a/b")));
    assert_eq!(names(&tree.rows()), ["a/b/c/-", "  one.txt", "  two.txt", "z.txt"]);
    // And a second thing that comes into `a` ends the chain at once: the line is `a` with what is in it.
    fs::write(dir.join("a/new.txt"), "").unwrap();
    assert!(tree.refresh());
    assert_eq!(names(&tree.rows()), ["a/-", "  b/c/-", "    one.txt", "    two.txt", "  new.txt", "z.txt"]);
}
