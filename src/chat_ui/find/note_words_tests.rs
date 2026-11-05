//! A note that the window changes in place (`ChatLog::note_setting`: a slider that is moved again says its new value in the same line) is found by its new
//! words and by none of the old, also when the new words are as long as the old ones. The find keeps what it found for the rows that it saw unchanged, and a
//! note is known by its words and not only by how many there are.
use super::*;

fn note(text: &str) -> Item {
    Item::Note { text: text.into(), bad: false }
}

fn message(text: &str) -> Item {
    Item::User { text: text.into(), queued: false, files: Vec::new() }
}

#[test]
fn a_note_that_says_other_words_of_the_same_length_stops_being_found_by_the_old_ones() {
    let mut items = vec![message("go"), note("Thinking set to Low.")];
    let mut find = Find::default();
    find.open(&items);
    find.ask(&items, "to low");
    assert_eq!(find.matches, [1]);
    items[1] = note("Thinking set to Max.");
    find.refresh(&items);
    assert!(find.matches.is_empty(), "the old words are not in the note now: {:?}", find.matches);
}

#[test]
fn a_note_that_says_other_words_of_the_same_length_is_found_by_the_new_ones() {
    let mut items = vec![message("go"), note("Thinking set to Low.")];
    let mut find = Find::default();
    find.open(&items);
    find.ask(&items, "to max");
    assert!(find.matches.is_empty());
    items[1] = note("Thinking set to Max.");
    find.refresh(&items);
    assert_eq!(find.matches, [1], "the note says it now");
}

#[test]
fn a_note_that_was_taken_away_and_one_that_came_in_its_place_are_read_again() {
    let mut items = vec![message("go"), note("Model set to B.")];
    let mut find = Find::default();
    find.open(&items);
    find.ask(&items, "model set");
    assert_eq!(find.matches, [1]);
    items.truncate(1);
    find.refresh(&items);
    assert!(find.matches.is_empty());
    items.push(note("Model set to C."));
    find.refresh(&items);
    assert_eq!(find.matches, [1]);
}

#[test]
fn a_red_note_and_a_quiet_one_with_the_same_words_are_two_rows() {
    let quiet = note("same words");
    let red = Item::Note { text: "same words".into(), bad: true };
    assert_ne!(quick_item_sig(&quiet), quick_item_sig(&red));
    assert_eq!(quick_item_sig(&quiet), quick_item_sig(&note("same words")));
    assert_ne!(quick_item_sig(&quiet), quick_item_sig(&note("same wordz")));
}
