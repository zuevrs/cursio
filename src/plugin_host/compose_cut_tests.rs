//! The words that a plugin puts into a person's field (`ui.compose.insert`) are cut at the most that the host takes, and the cut falls between whole clusters: a letter is not left without its
//! accent, and a flag is not left with one of its two letters, at the edge where the rest is thrown away (`graphemes::head_bytes`).

use super::{MAX_COMPOSE_BYTES, cut_at};
use crate::graphemes::is_edge;

/// `lead` bytes of plain letters and then `tail`, so that the most that the host takes falls exactly where `tail` is meant to be torn.
fn text_torn_at_the_most(lead: usize, tail: &str) -> String {
    format!("{}{tail}", "a".repeat(lead))
}

#[test]
fn a_letter_whose_accent_comes_after_the_most_is_left_out_whole() {
    // `e` ends at the most and its accent (a mark of its own) begins there: a cut at the most keeps an `e` that lost its accent.
    let text = text_torn_at_the_most(MAX_COMPOSE_BYTES - 1, "e\u{301} and more");
    let told = cut_at(&text, MAX_COMPOSE_BYTES);
    assert!(told.len() <= MAX_COMPOSE_BYTES, "{}", told.len());
    assert!(is_edge(&text, told.len()), "the cut tore the letter from its accent: the text ends in {:?}", told.chars().rev().take(2).collect::<Vec<_>>());
    assert!(!told.ends_with('e'), "the letter that the accent belongs to is not kept without it");
}

#[test]
fn a_flag_of_which_only_one_letter_fits_is_left_out_whole() {
    // A flag is two regional letters of four bytes each: the first fits and the second begins at the most.
    let text = text_torn_at_the_most(MAX_COMPOSE_BYTES - 4, "\u{1f1f7}\u{1f1fa} and more");
    let told = cut_at(&text, MAX_COMPOSE_BYTES);
    assert!(told.len() <= MAX_COMPOSE_BYTES, "{}", told.len());
    assert!(is_edge(&text, told.len()), "the cut kept half a flag");
}

#[test]
fn words_that_fit_are_given_whole_and_a_cut_that_tears_nothing_is_taken_as_it_is() {
    let short = "a\u{e9} \u{1f468}\u{200d}\u{1f469}\u{200d}\u{1f467} done";
    assert_eq!(cut_at(short, MAX_COMPOSE_BYTES), short);
    // The cut falls between two whole letters: nothing is taken off the end to make it so.
    let plain = text_torn_at_the_most(MAX_COMPOSE_BYTES, "b");
    assert_eq!(cut_at(&plain, MAX_COMPOSE_BYTES).len(), MAX_COMPOSE_BYTES);
}
