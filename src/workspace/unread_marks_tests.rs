//! The marks that a person puts on a pane (`unread_marks.rs`): what is put, taken off and capped, what the file keeps and reads again, a mark that is told by the computer, the server and the number of its pane,
//! and the hold on a pane that was marked in front. Nothing here is a window; the files are the test's own, in a folder that is gone when the test ends.

use super::unread_marks::{Key, MOST, Marks, State};
use std::path::PathBuf;

/// The file of a test: in a folder of its own, not made yet.
fn file(name: &str) -> PathBuf {
    crate::testkit::scratch::fresh(&format!("unread-marks-{name}")).join("unread_marks.json")
}

/// The pane `pane` of this computer's server.
fn key(pane: u32) -> Key {
    Key::new(None, 7, pane)
}

#[test]
fn a_pane_is_marked_once_and_a_pane_that_is_marked_again_is_the_newest() {
    let mut marks = Marks::default();
    assert!(marks.put(key(1)) && marks.put(key(2)));
    assert!(!marks.put(key(2)), "the newest, marked again, changes nothing");
    assert!(marks.put(key(1)), "an older one marked again goes to the end");
    assert_eq!(marks.keys(), [key(2), key(1)]);
    assert!(marks.has(&key(1)) && !marks.has(&key(3)));
}

#[test]
fn a_mark_that_is_taken_off_is_gone_and_one_that_was_not_there_says_so() {
    let mut marks = Marks::default();
    marks.put(key(1));
    marks.put(key(2));
    assert!(marks.take(&key(1)));
    assert!(!marks.take(&key(1)), "it was taken off already");
    assert_eq!(marks.keys(), [key(2)]);
    assert!(marks.take(&key(2)) && marks.is_empty());
}

#[test]
fn a_thousand_marks_are_kept_and_the_oldest_go_first() {
    assert_eq!(MOST, 1000, "the cap that the person was promised");
    let mut marks = Marks::default();
    for pane in 0..1005 {
        marks.put(key(pane));
    }
    assert_eq!(marks.keys().len(), MOST);
    assert_eq!(marks.keys().first(), Some(&key(5)), "the five oldest went");
    assert_eq!(marks.keys().last(), Some(&key(1004)));
    assert!(!marks.has(&key(4)) && marks.has(&key(5)));
    // A pane that is marked again is a new mark and not a place lost: the oldest that is left goes before it does.
    marks.put(key(5));
    marks.put(key(2000));
    assert!(marks.has(&key(5)) && !marks.has(&key(6)), "the oldest that was left went, and not the pane that was marked again");
}

#[test]
fn a_window_with_no_file_keeps_its_marks_in_memory_and_tells_them_by_computer_server_and_number() {
    let mut state = State::default();
    assert!(!state.has_for(None, 7, 1), "nothing is marked before the first look");
    state.put(key(1));
    assert!(state.marks().has(&key(1)));
    assert!(state.has_for(None, 7, 1));
    assert!(!state.has_for(None, 8, 1) && !state.has_for(Some("box"), 7, 1) && !state.has_for(None, 7, 2), "another server, another computer and another pane are not it");
    state.take(&key(1));
    assert!(state.marks().is_empty() && !state.has_for(None, 7, 1));
}

#[test]
fn a_mark_is_told_by_the_computer_the_server_and_the_number_of_its_pane() {
    let path = file("told");
    let mut state = State::at(path.clone());
    state.put(Key::new(Some("box"), 9, 3));
    let mut again = State::at(path);
    assert!(again.marks().has(&Key::new(Some("box"), 9, 3)));
    for other in [Key::new(None, 9, 3), Key::new(Some("box"), 8, 3), Key::new(Some("box"), 9, 4), Key::new(Some("gate"), 9, 3)] {
        assert!(!again.marks().has(&other), "{other:?} is another pane");
    }
}

#[test]
fn the_marks_are_kept_in_the_file_and_read_again_by_another_window() {
    let path = file("round");
    assert!(State::at(path.clone()).marks().is_empty(), "no file is no marks");
    let mut first = State::at(path.clone());
    first.put(key(3));
    first.put(key(4));
    assert!(path.exists(), "the file is written when a pane is marked");
    let mut second = State::at(path.clone());
    assert_eq!(second.marks().keys(), [key(3), key(4)], "in the order they were put");
    second.take(&key(3));
    assert_eq!(State::at(path).marks().keys(), [key(4)], "and a mark that is taken off is off the file too");
}

#[test]
fn a_window_that_takes_a_mark_off_leaves_the_marks_that_another_window_wrote() {
    let path = file("two");
    let (mut one, mut other) = (State::at(path.clone()), State::at(path.clone()));
    one.put(key(1));
    // The other window has read nothing since: its mark is added to what the file has now, not to what it held.
    other.put(key(2));
    one.take(&key(1));
    assert_eq!(State::at(path).marks().keys(), [key(2)]);
}

#[test]
fn a_file_that_cannot_be_read_is_no_marks_and_is_kept_beside() {
    let path = file("bad");
    std::fs::create_dir_all(path.parent().expect("a folder")).expect("the folder");
    std::fs::write(&path, b"{ this is not what was written").expect("a file");
    assert!(Marks::load(&path).is_empty());
    assert!(path.with_file_name("unread_marks.json.bad").exists(), "it is kept before a mark is written over it");
}

#[test]
fn a_file_with_more_than_the_most_is_read_as_the_newest_of_them() {
    let path = file("long");
    std::fs::create_dir_all(path.parent().expect("a folder")).expect("the folder");
    let list: Vec<String> = (0..1010).map(|pane| format!("{{\"server\":7,\"pane\":{pane}}}")).collect();
    std::fs::write(&path, format!("{{\"marks\":[{}]}}", list.join(","))).expect("a file");
    let marks = Marks::load(&path);
    assert_eq!(marks.keys().len(), MOST);
    assert_eq!(marks.keys().first(), Some(&key(10)));
}

#[test]
fn the_pane_that_was_marked_in_front_is_not_looked_at_until_it_is_left() {
    let mut state = State::at(file("hold"));
    assert!(state.looks_at(3), "nothing is held: the pane in front is looked at");
    state.hold(3);
    assert!(!state.looks_at(3) && !state.looks_at(3), "it is in front still");
    assert!(state.looks_at(4), "another pane is in front: the hold on the first is let go");
    assert!(state.looks_at(3), "and it is looked at when it comes in front again");
}
