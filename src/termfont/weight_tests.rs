//! A number for `font.weight` on a family that has no weights to tell apart (rex p1, t4): how such a family is known, what is said of it and how often.

use super::*;
use std::cell::RefCell;

#[test]
fn a_family_has_weights_when_the_thinnest_and_the_heaviest_ask_are_two_faces() {
    // Two faces: a regular for the light weights and a bold from the middle up.
    assert!(has_weights_by(|number| number >= 500.0));
    // One face for every number: a bitmap font, an emoji set, a symbol font.
    assert!(!has_weights_by(|_| 7_u32));
}

#[test]
fn only_the_two_ends_of_the_range_are_asked_and_the_range_is_the_one_the_file_may_name() {
    let asked = RefCell::new(Vec::new());
    has_weights_by(|number| {
        asked.borrow_mut().push(number);
        0_u8
    });
    assert_eq!(asked.into_inner(), vec![100.0, 900.0], "a number is asked for at each end, never the middle, and never more");
}

#[test]
fn the_line_names_the_family_and_the_number_and_is_one_plain_line() {
    let line = weight_without_axis_line("Monaco", 350);
    assert_eq!(line, "config: font.weight 350 changes nothing for \"Monaco\": the family has one weight to draw");
    assert!(!line.contains('\n') && !line.contains("os error") && !line.ends_with('.'), "{line}");
    // A name with a quote or an emoji in it is shown whole and in one line, as Debug writes a string.
    let odd = weight_without_axis_line("My \"Mono\" \u{1F600}", 100);
    assert!(odd.contains("\\\"Mono\\\"") && !odd.contains('\n'), "{odd}");
}

#[test]
fn a_family_and_a_number_are_told_once_and_another_number_or_family_is_told_again() {
    let mut said = Vec::new();
    assert!(first_telling(&mut said, "Monaco", 350), "the first time is a telling");
    assert!(!first_telling(&mut said, "Monaco", 350), "the second time, in the same run, is not");
    assert!(first_telling(&mut said, "Monaco", 360), "another number is a new thing to say");
    assert!(first_telling(&mut said, "Courier", 350), "another family is a new thing to say");
    assert!(!first_telling(&mut said, "Courier", 350));
    assert_eq!(said.len(), 3, "a thing is kept once: {said:?}");
}
