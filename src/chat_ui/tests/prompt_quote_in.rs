//! `prompt_marks::quote_in`: what the way in for a quote does to a draft. The words stand behind `> ` on lines of their own, a blank line holds the quote apart from what is
//! before it and from the comment that is written after it, no byte of the words is changed, and the caret ends where the comment goes.

use crate::chat_ui::prompt_marks::{Edit, active, quote_in, toggle_block, Block};

/// The draft after the quote went in, and where the caret stands in it.
fn put(text: &str, at: usize, words: &str) -> (String, usize) {
    let edit = quote_in(text, at, words).expect("the words are quoted");
    assert_eq!(edit.range, at..at, "the quote is written at the caret and takes nothing away");
    assert_eq!(edit.select.start, edit.select.end, "the caret is not a selection");
    let done = edit.applied(text);
    (done, edit.select.start)
}

#[test]
fn a_quote_in_an_empty_draft_has_the_caret_after_one_blank_line() {
    let (draft, caret) = put("", 0, "one\ntwo");
    assert_eq!(draft, "> one\n> two\n\n");
    assert_eq!(caret, draft.len(), "the comment is written at the end");
}

#[test]
fn a_quote_after_words_begins_on_a_paragraph_of_its_own() {
    for (before, expect) in [("my reply", "my reply\n\n> w\n\n"), ("my reply\n", "my reply\n\n> w\n\n"), ("my reply\n\n", "my reply\n\n> w\n\n")] {
        let (draft, caret) = put(before, before.len(), "w");
        assert_eq!(draft, expect, "after {before:?}");
        assert_eq!(caret, draft.len());
    }
}

#[test]
fn what_stood_after_the_caret_goes_below_the_comment() {
    // The caret is at the end of a line that has more lines after it.
    let (draft, caret) = put("A\nB", 1, "w");
    assert_eq!(draft, "A\n\n> w\n\n\nB");
    assert_eq!(&draft[caret..], "\nB", "the rest of the draft follows the empty line where the comment goes");
    // The caret is in the middle of a line.
    let (draft, caret) = put("AB", 1, "w");
    assert_eq!(draft, "A\n\n> w\n\n\nB");
    assert_eq!(&draft[caret..], "\nB");
}

#[test]
fn the_words_keep_every_byte_and_empty_lines_are_only_a_mark() {
    let words = "привет  🦀\n\n  indented\twith a tab \n```rs\nlet a = 1;\n```";
    let (draft, _) = put("", 0, words);
    assert_eq!(draft, "> привет  🦀\n>\n>   indented\twith a tab \n> ```rs\n> let a = 1;\n> ```\n\n");
    // Each line of the quote is the line of the words, behind the mark.
    for (line, original) in draft.lines().zip(words.split('\n')) {
        assert_eq!(line.strip_prefix('>').map(|rest| rest.strip_prefix(' ').unwrap_or(rest)), Some(original), "the line {original:?}");
    }
}

#[test]
fn trailing_breaks_of_the_words_do_not_add_blank_lines_and_blank_words_are_refused() {
    let (draft, _) = put("", 0, "one\n\n\n");
    assert_eq!(draft, "> one\n\n");
    assert!(quote_in("text", 4, "").is_none());
    assert!(quote_in("text", 4, " \n\t\n").is_none());
}

#[test]
fn a_caret_inside_a_character_is_moved_to_its_edge() {
    let text = "ы🦀";
    for at in 0..=text.len() + 2 {
        let edit = quote_in(text, at, "q").expect("quoted");
        assert!(text.is_char_boundary(edit.range.start), "the quote is written on the edge of a character (caret {at})");
        let done = edit.applied(text);
        assert!(done.contains('ы') && done.contains('🦀'), "no letter is lost: {done:?}");
    }
}

#[test]
fn the_quote_is_a_quote_for_the_bar_and_the_comment_after_it_is_not() {
    let (draft, caret) = put("", 0, "one\ntwo");
    // The lines of the quote are all in a quote.
    let quote = 0.."> one\n> two".len();
    assert!(active(&draft, quote.clone()).block(Block::Quote), "the quote lines are lit as a quote");
    // The line where the comment goes is not.
    assert!(!active(&draft, caret..caret).block(Block::Quote), "the comment is not a line of the quote");
    // Taking the quote off with the bar's command gives the words back as they were.
    let edit: Edit = toggle_block(&draft, quote, Block::Quote).expect("the quote is taken off");
    assert_eq!(edit.applied(&draft), "one\ntwo\n\n");
}
