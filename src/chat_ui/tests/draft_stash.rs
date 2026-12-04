//! The draft that Control-S puts aside (`draft_stash`): what the key does from what the field and the slot hold, and how a second draft joins the first in the one slot, with its chips where
//! they stand and its files once. The window side (the key, the field, the next message) is in `window_tests/draft_stash.rs`.

use crate::chat_ui::Attached;
use crate::chat_ui::draft_stash::{Stash, Step, step};
use crate::scrollsave::SavedChip;

fn chip(start: usize, end: usize, label: &str) -> SavedChip {
    SavedChip { start, end, id: format!("file:{label}"), label: label.to_string() }
}

fn file(path: &str) -> Attached {
    Attached { path: path.to_string(), size: 3, lines: Some(1), pill: None }
}

#[test]
fn the_key_puts_a_draft_aside_brings_it_back_from_an_empty_field_and_otherwise_is_not_taken() {
    assert_eq!(step(true, false), Step::Put);
    assert_eq!(step(true, true), Step::Put, "a second draft joins the first");
    assert_eq!(step(false, true), Step::Bring);
    assert_eq!(step(false, false), Step::Nothing);
}

#[test]
fn a_second_draft_stands_after_the_first_in_a_paragraph_of_its_own_and_its_chips_move_with_it() {
    let first = Stash { text: "read @a.rs".into(), chips: vec![chip(5, 10, "a.rs")], files: vec![file("/w/one.png")] };
    let second = Stash { text: "then @b.rs".into(), chips: vec![chip(5, 10, "b.rs")], files: vec![file("/w/two.png")] };
    let both = first.then(second);
    assert_eq!(both.text, "read @a.rs\n\nthen @b.rs");
    // The first chip is where it stood, the second as far on as the first words and the gap between went.
    let shift = "read @a.rs\n\n".len();
    assert_eq!(both.chips, vec![chip(5, 10, "a.rs"), chip(5 + shift, 10 + shift, "b.rs")]);
    assert_eq!(both.files.iter().map(|file| file.path.as_str()).collect::<Vec<_>>(), ["/w/one.png", "/w/two.png"]);
}

#[test]
fn a_file_that_is_aside_already_is_not_there_twice_and_an_empty_draft_leaves_no_gap() {
    let first = Stash { text: String::new(), chips: Vec::new(), files: vec![file("/w/one.png")] };
    let second = Stash { text: "look".into(), chips: vec![chip(0, 4, "look")], files: vec![file("/w/one.png"), file("/w/two.png")] };
    let both = first.then(second);
    assert_eq!(both.text, "look", "nothing was written first, so there is no paragraph break before the words");
    assert_eq!(both.chips, vec![chip(0, 4, "look")], "and the chip stands where it stood");
    assert_eq!(both.files.iter().map(|file| file.path.as_str()).collect::<Vec<_>>(), ["/w/one.png", "/w/two.png"]);
}
