//! What the row of a change says when the call changed more than one file (`rich::files_words`): the number of files, each counted once, and the
//! files that a cut change left out whole are in it. The drawing of the row is in `window_tests/files_row.rs`.

use super::*;

fn file(name: &str) -> Detail {
    Detail::File(name.into())
}

fn line(text: &str) -> Detail {
    Detail::Added(text.into())
}

#[test]
fn a_call_that_changed_several_files_says_how_many_and_one_that_changed_one_says_nothing() {
    assert_eq!(rich::files_words(&[]), None);
    assert_eq!(rich::files_words(&[line("x")]), None, "lines with no file are no file");
    assert_eq!(rich::files_words(&[file("a.rs"), line("x"), line("y")]), None, "one file is the path of the row");
    assert_eq!(rich::files_words(&[file("a.rs"), line("x"), file("b.rs"), line("y")]).as_deref(), Some("2 files"));
    assert_eq!(rich::files_words(&[file("a.rs"), file("b.rs"), file("c.rs")]).as_deref(), Some("3 files"));
}

#[test]
fn a_file_that_the_call_names_twice_is_one_and_the_files_that_a_cut_left_out_are_counted() {
    assert_eq!(rich::files_words(&[file("a.rs"), line("x"), file("a.rs"), line("y")]), None, "the same file twice is one");
    // A patch of 2,000 files of which the card names the first and counts the others: the row says what was changed.
    let cut = Detail::Cut { added: 3, removed: 2, files: 1_999 };
    assert_eq!(rich::files_words(&[file("a.rs"), line("x"), cut.clone()]).as_deref(), Some("2,000 files"), "thousands are told apart");
    assert_eq!(rich::files_words(&[cut]).as_deref(), Some("1,999 files"), "and a cut with no name before it still counts");
    // A cut that left out lines of a file and no file is not one.
    assert_eq!(rich::files_words(&[file("a.rs"), Detail::Cut { added: 0, removed: 90, files: 0 }]), None);
}
