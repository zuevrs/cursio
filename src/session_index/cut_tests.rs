//! The line that a hit shows is cut where the text goes on, and a word that the cut tears is let go of whole. A word is a run of letters and digits and the
//! accents that are written apart from their letters (`tokens` takes it so), so an accent of that kind is no end of a word: a cut that sees it as one leaves
//! the start of a word, or a mark with no letter, at the end of the line.

use super::*;

fn words(query: &str) -> Words {
    Words::parse(query).expect("a query that has a word")
}

#[test]
fn a_word_that_the_cut_before_it_tears_is_let_go_of_whole_when_it_has_an_accent_written_apart() {
    // The sixteen letters that are kept before `needle` begin in the middle of `qxe\u{301}yyyy`: all of that word goes, and no accent stands with no letter.
    let text = "qxe\u{301}yyyy abc defg needle";
    let (line, _) = excerpt(text, &words("needle"));
    assert_eq!(line, "\u{2026}abc defg needle");
}

#[test]
fn a_word_that_the_cut_before_it_tears_after_an_accent_written_apart_is_let_go_of_whole() {
    // The cut falls just after the accent of `qwe\u{301}xyz`: what is left of the word, `xyz`, goes too.
    let text = "qwe\u{301}xyz abc defg hi needle";
    let (line, _) = excerpt(text, &words("needle"));
    assert_eq!(line, "\u{2026}abc defg hi needle");
}

#[test]
fn a_word_that_the_cut_after_it_tears_is_let_go_of_whole_when_it_has_an_accent_written_apart() {
    // The kept part after `needle` ends in the middle of `ab\u{301}cdef`: all of that word goes, and its letter does not lose its accent.
    let text = format!("needle {}ab\u{301}cdef", "word ".repeat(17));
    let (line, _) = excerpt(&text, &words("needle"));
    assert_eq!(line, format!("needle{}\u{2026}", " word".repeat(17)));
}
