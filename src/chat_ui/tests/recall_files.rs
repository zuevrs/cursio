//! What the arrow up keeps of a message besides its words: the files that went along with it (b220). The window tests of
//! `window_tests/recall_files.rs` say what the field does with them; here is the list that holds them.

use super::*;

fn files(paths: &[&str]) -> Vec<String> {
    paths.iter().map(|path| path.to_string()).collect()
}

#[test]
fn a_message_is_kept_with_its_files_and_the_arrows_say_which_come_with_each() {
    let mut recall = Recall::default();
    recall.push("first", &files(&["/p/a.png"]));
    recall.push("second", &[]);
    recall.push("third", &files(&["/p/b.png", "/p/c.md"]));
    assert_eq!(recall.older("", 0).as_deref(), Some("third"));
    assert_eq!(recall.files(), files(&["/p/b.png", "/p/c.md"]));
    assert_eq!(recall.older("third", 5).as_deref(), Some("second"));
    assert!(recall.files().is_empty(), "a message that had none brings none");
    assert_eq!(recall.older("second", 6).as_deref(), Some("first"));
    assert_eq!(recall.files(), files(&["/p/a.png"]));
    assert_eq!(recall.older("first", 5).as_deref(), Some("first"), "at the oldest it stays, and so do its files");
    assert_eq!(recall.files(), files(&["/p/a.png"]));
    // Down goes forward again, and past the last the field is empty and nothing goes along with it.
    assert_eq!(recall.newer("first", 5).as_deref(), Some("second"));
    assert_eq!(recall.newer("second", 6).as_deref(), Some("third"));
    assert_eq!(recall.files(), files(&["/p/b.png", "/p/c.md"]));
    assert_eq!(recall.newer("third", 5).as_deref(), Some(""));
    assert!(recall.files().is_empty());
}

#[test]
fn the_same_words_with_other_files_are_another_message_and_the_same_message_twice_is_kept_once() {
    let mut recall = Recall::default();
    recall.push("look", &files(&["/p/a.png"]));
    recall.push("look", &files(&["/p/a.png"]));
    assert_eq!(recall.said.len(), 1, "the same words with the same files, twice in a row, are one message");
    recall.push("look", &files(&["/p/b.png"]));
    recall.push("look", &[]);
    assert_eq!(recall.said.len(), 3, "words that came with other files, or with none, are not the one before");
    assert_eq!(recall.older("", 0).as_deref(), Some("look"));
    assert!(recall.files().is_empty());
    assert_eq!(recall.older("look", 4).as_deref(), Some("look"));
    assert_eq!(recall.files(), files(&["/p/b.png"]));
}

#[test]
fn files_alone_are_a_message_and_nothing_at_all_is_none() {
    let mut recall = Recall::default();
    recall.push("words", &[]);
    recall.push("", &files(&["/p/a.png"]));
    recall.push("  \n ", &[]);
    assert_eq!(recall.said.len(), 2, "a blank message with no file is not one");
    assert_eq!(recall.older("", 0).as_deref(), Some(""), "files alone come back as an empty field and their files");
    assert_eq!(recall.files(), files(&["/p/a.png"]));
    // The field is still empty and still what was brought back, so the arrow goes on to the message before.
    assert_eq!(recall.older("", 0).as_deref(), Some("words"));
    assert!(recall.files().is_empty());
}

#[test]
fn what_the_arrow_brought_is_let_go_of_by_a_message_that_is_sent_and_by_escape() {
    let mut recall = Recall::default();
    recall.push("old", &files(&["/p/a.png"]));
    assert_eq!(recall.older("", 0).as_deref(), Some("old"));
    recall.brought = files(&["/p/a.png"]);
    assert!(recall.leave("old"), "Escape leaves what was brought back");
    assert!(recall.brought.is_empty(), "and its files are the field's own now");
    assert_eq!(recall.older("old", 3), None, "the arrows are the editor's again");
    assert!(recall.files().is_empty(), "nothing is brought while they are");
    recall.brought = files(&["/p/left.png"]);
    recall.push("newer", &[]);
    assert!(recall.brought.is_empty(), "a message that was sent takes the field's files with it");
}
