//! The chips of a draft and a plugin's answer: marks in place of chips, and the chips back where the marks are put. Nothing here opens a window: words and chips are plain values.

use super::anchors::{MARK_FIRST, MAX_CHIPS, Trouble, mask, replaced};
use crate::scrollsave::SavedChip;

fn chip(start: usize, end: usize, id: &str, label: &str) -> SavedChip {
    SavedChip { start, end, id: id.into(), label: label.into() }
}

/// A draft `look at @src/main.rs and @docs/a.md please` with its two chips as the field keeps them (a chip's words end in the space after it).
fn draft() -> (String, Vec<SavedChip>) {
    let text = "look at @src/main.rs and @docs/a.md please".to_string();
    let first = text.find("@src").expect("a mention");
    let second = text.find("@docs").expect("a mention");
    let chips = vec![chip(first, first + "@src/main.rs ".len(), "file:src/main.rs", "main.rs"), chip(second, second + "@docs/a.md ".len(), "file:docs/a.md", "a.md")];
    (text, chips)
}

#[test]
fn each_chip_of_the_stretch_is_taken_out_for_a_mark_and_nothing_of_its_path_is_in_the_words() {
    let (text, chips) = draft();
    let masked = mask(&text, 0..text.len(), &chips).expect("the whole draft is masked");
    let (one, two) = (char::from_u32(MARK_FIRST).unwrap(), char::from_u32(MARK_FIRST + 1).unwrap());
    assert_eq!(masked.text, format!("look at {one}and {two}please"));
    assert!(!masked.text.contains("src") && !masked.text.contains("docs"), "a plugin is told of no path: {}", masked.text);
    assert_eq!(masked.anchors.len(), 2);
    assert_eq!((masked.anchors[0].kind(), masked.anchors[1].kind()), ("file", "file"));
    assert_eq!(masked.anchors[0].words, "@src/main.rs ");
}

#[test]
fn only_the_chips_in_the_stretch_are_taken_and_a_chip_that_is_cut_by_it_is_refused() {
    let (text, chips) = draft();
    let first_end = chips[0].end;
    let masked = mask(&text, 0..first_end, &chips).expect("a stretch that ends on a chip");
    assert_eq!(masked.anchors.len(), 1, "the second chip is outside the stretch");
    let second = &chips[1];
    let only_second = mask(&text, second.start..text.len(), &chips).expect("a stretch that begins on a chip");
    assert_eq!(only_second.anchors.len(), 1);
    assert_eq!(mask(&text, 0..chips[0].start + 3, &chips), Err(Trouble::Split), "a selection that ends inside a chip");
    assert_eq!(mask(&text, chips[0].start + 2..text.len(), &chips), Err(Trouble::Split), "and one that begins inside it");
    assert_eq!(mask(&text, 0..text.len() + 5, &chips), Err(Trouble::Range));
}

#[test]
fn chips_that_overlap_or_stand_where_no_words_are_are_not_trusted() {
    let (text, mut chips) = draft();
    chips[1].start = chips[0].start + 2;
    assert_eq!(mask(&text, 0..text.len(), &chips), Err(Trouble::Chips), "the field keeps no overlapping chips, so none is believed");
    let hollow = vec![chip(3, 3, "file:x", "x")];
    assert_eq!(mask(&text, 0..text.len(), &hollow), Err(Trouble::Chips));
    let many: Vec<SavedChip> = (0..=MAX_CHIPS).map(|at| chip(at * 2, at * 2 + 1, &format!("file:{at}"), "f")).collect();
    let long = "ab".repeat(MAX_CHIPS + 2);
    assert_eq!(mask(&long, 0..long.len(), &many), Err(Trouble::TooMany));
    assert_eq!(mask("one \u{e000} two", 0..9, &[]), Err(Trouble::Marked), "a letter of the block that a mark would be taken for");
}

#[test]
fn an_answer_that_moves_the_marks_puts_each_chip_where_its_mark_stands_with_its_own_words() {
    let (text, chips) = draft();
    let masked = mask(&text, 0..text.len(), &chips).expect("masked");
    let (one, two) = (masked.anchors[0].mark, masked.anchors[1].mark);
    let built = masked.rebuild(&format!("Bug: {two}is the doc and {one}is the code")).expect("every mark once, in another order");
    assert_eq!(built.text, "Bug: @docs/a.md is the doc and @src/main.rs is the code");
    assert_eq!(built.chips.len(), 2);
    assert_eq!(&built.text[built.chips[0].start..built.chips[0].end], "@docs/a.md ");
    assert_eq!((built.chips[0].id.as_str(), built.chips[0].label.as_str()), ("file:docs/a.md", "a.md"));
    assert_eq!(&built.text[built.chips[1].start..built.chips[1].end], "@src/main.rs ");
    assert_eq!(built.chips[1].id, "file:src/main.rs");
}

#[test]
fn an_answer_that_loses_repeats_or_makes_up_a_mark_is_refused() {
    let (text, chips) = draft();
    let masked = mask(&text, 0..text.len(), &chips).expect("masked");
    let (one, two) = (masked.anchors[0].mark, masked.anchors[1].mark);
    assert_eq!(masked.rebuild(&format!("only {one}")), Err(Trouble::Lost(two)), "a rewrite never drops a chip");
    assert_eq!(masked.rebuild(&format!("{one}{one}{two}")), Err(Trouble::Twice(one)), "nor says one twice");
    let made_up = char::from_u32(MARK_FIRST + 5).unwrap();
    assert_eq!(masked.rebuild(&format!("{one}{two}{made_up}")), Err(Trouble::Invented(made_up)), "nor makes one up");
    assert!(masked.rebuild("no marks at all").is_err());
}

#[test]
fn a_letter_that_would_join_a_chip_into_one_character_is_refused_and_a_plain_one_is_not() {
    let (text, chips) = draft();
    let masked = mask(&text, 0..text.len(), &chips).expect("masked");
    let (one, two) = (masked.anchors[0].mark, masked.anchors[1].mark);
    assert!(masked.rebuild(&format!("{one}\u{301} {two}")).is_err(), "an accent after the chip's last space is one character with it");
    assert!(masked.rebuild(&format!("{one}{two}.")).is_ok(), "a full stop is a character of its own");
    assert!(masked.rebuild(&format!("Привет, {one}— это {two}код\n```rust\nfn main() {{}}\n```")).is_ok(), "Cyrillic, code and lines are words");
}

#[test]
fn the_draft_is_made_again_with_the_stretch_replaced_and_every_chip_where_it_stands() {
    let (text, chips) = draft();
    let range = chips[0].start..chips[0].end + "and ".len();
    let masked = mask(&text, range.clone(), &chips).expect("a stretch that holds the first chip");
    let mark = masked.anchors[0].mark;
    let built = masked.rebuild(&format!("a much longer start with {mark}here ")).expect("rebuilt");
    let (now, now_chips) = replaced(&text, range, &chips, &built).expect("replaced");
    assert_eq!(now, "look at a much longer start with @src/main.rs here @docs/a.md please");
    assert_eq!(now_chips.len(), 2);
    for held in &now_chips {
        let words = &now[held.start..held.end];
        assert!(words == "@src/main.rs " || words == "@docs/a.md ", "{words:?}");
    }
    assert!(now_chips[0].start < now_chips[1].start, "in order of place");
    assert_eq!(replaced(&text, 0..text.len() + 1, &chips, &built), None, "a stretch that is not the draft's words changes nothing");
}

#[test]
fn a_draft_with_no_chip_is_the_words_as_they_are() {
    let masked = mask("Привет\nмир", 0.."Привет\nмир".len(), &[]).expect("masked");
    assert_eq!(masked.text, "Привет\nмир");
    assert!(masked.anchors.is_empty());
    let built = masked.rebuild("Здравствуй\n\tмир").expect("rebuilt");
    assert_eq!(built.text, "Здравствуй\n\tмир");
    assert!(built.chips.is_empty());
}
