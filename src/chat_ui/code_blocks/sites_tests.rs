//! The texts of an answer that the window lights the words of (`answer_sites`), which the find counts its places in: the places of the words that are drawn, and none for what is only written.
use super::*;
use crate::find_kit::Options;

fn matcher(words: &str) -> Matcher {
    Matcher::new(words, Options { case: false, word: false, regex: false })
}

/// How many places the words have in the texts that an answer is drawn from.
fn places(text: &str, words: &str) -> usize {
    let matcher = matcher(words);
    answer_sites(text).iter().map(|site| site.count(&matcher)).sum()
}

#[test]
fn the_words_of_paragraphs_headings_quotes_and_lists_are_places_and_the_marks_round_them_are_not() {
    let text = "# A needle\n\nA needle in a *needle* stack.\n\n> a needle\n\n- needle one\n- two needle\n\n1. needle";
    assert_eq!(places(text, "needle"), 7, "one in the heading, two in the paragraph, one in the quotation, two bullets and one numbered");
    assert_eq!(places(text, "*"), 0, "the marks of emphasis are not drawn");
    assert_eq!(places(text, "# "), 0, "and neither is the mark of a heading");
}

#[test]
fn the_address_of_a_link_is_no_place_and_the_words_of_the_link_are() {
    assert_eq!(places("see [the needle](https://example.com/needle) now", "needle"), 1);
    assert_eq!(places("see [the docs](https://example.com/needle) now", "needle"), 0);
}

#[test]
fn a_block_of_code_has_a_place_in_each_line_that_says_the_words_and_a_diagram_has_none() {
    assert_eq!(places("```rust\nlet needle = 1;\nneedle();\n```", "needle"), 2);
    assert_eq!(places("```mermaid\nflowchart TD\n  A[needle] --> B\n```", "needle"), 0, "a diagram is a card of its own, and its words are not lit");
}

#[test]
fn a_long_answer_that_is_cut_into_rows_has_a_place_for_each_word_it_says() {
    // Twenty paragraphs: more blocks than the cut at which an answer becomes a row for each of its parts.
    let text: String = (0..20).map(|n| format!("paragraph {n} says a needle.\n\n")).collect();
    assert_eq!(places(&text, "needle"), 20);
    assert_eq!(places(&text, "paragraph"), 20);
}
