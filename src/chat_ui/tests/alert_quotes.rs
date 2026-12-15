//! The marker of a GitHub alert at the start of a quotation (`> [!NOTE]`) is made the bold word of its kind, and the quotation stays one block. What is read is
//! the text that the cut gives the view, for the five markers, for a marker that is not where an alert has it, and for a quotation that is no alert. No size, colour or gap is pinned.

use super::*;
use crate::chat_ui::code_blocks::alert_worded;

const KINDS: [(&str, &str); 5] = [("NOTE", "Note"), ("TIP", "Tip"), ("IMPORTANT", "Important"), ("WARNING", "Warning"), ("CAUTION", "Caution")];

/// The words of the one quotation that `text` is, whatever else stands in it.
fn quote_of(text: &str) -> String {
    match blocks(text).as_slice() {
        [Block::Quote(words)] => words.clone(),
        other => panic!("not one quotation: {other:?}"),
    }
}

#[test]
fn each_of_the_five_markers_becomes_the_bold_word_of_its_kind_and_the_rest_stays() {
    for (marker, word) in KINDS {
        let expected = format!("**{word}**\nRead this before you run it.\nIt takes a minute.");
        assert_eq!(quote_of(&format!("> [!{marker}]\n> Read this before you run it.\n> It takes a minute.")), expected, "{marker}");
        assert_eq!(quote_of(&format!("> [!{}]\n> Read this before you run it.\n> It takes a minute.", marker.to_lowercase())), expected, "{marker} in lower case");
    }
}

#[test]
fn a_marker_with_words_after_it_on_its_line_keeps_them_and_a_marker_alone_is_the_word_alone() {
    assert_eq!(quote_of("> [!TIP] Run the tests first"), "**Tip** Run the tests first");
    assert_eq!(quote_of("> [!WARNING]"), "**Warning**");
    assert_eq!(quote_of("> [!CAUTION]\n>\n> Second paragraph."), "**Caution**\n\nSecond paragraph.");
}

#[test]
fn the_alert_stays_in_its_place_among_the_words_of_the_answer() {
    let parts = blocks("Before.\n\n> [!IMPORTANT]\n> Back it up.\n\nAfter.");
    assert_eq!(parts, vec![Block::Prose("Before.".into()), Block::Quote("**Important**\nBack it up.".into()), Block::Prose("After.".into())]);
}

#[test]
fn a_marker_that_stands_anywhere_but_at_the_start_of_the_first_line_is_words_like_any_others() {
    for text in [
        "> see [!NOTE] here",
        "> first line\n> [!NOTE]\n> more",
        "> [!NOTE]x",
        "> [!NOTE](https://example.com/note)",
        "> [!NOTE][1]",
        "> [!NOTES]\n> more",
        "> [!INFO]\n> more",
        "> [!]\n> more",
        "> [! NOTE]\n> more",
        "> [!NOTE\n> more]",
    ] {
        let lines: Vec<&str> = text.lines().map(|line| line.strip_prefix("> ").unwrap_or(line)).collect();
        assert_eq!(quote_of(text), lines.join("\n"), "{text:?}");
    }
    // Where no quotation stands the marker is not read at all.
    assert_eq!(blocks("[!NOTE]\nmore"), vec![Block::Prose("[!NOTE]\nmore".into())]);
    // Nor is one that a quotation holds inside itself: the library draws that quotation, and it is left to it.
    assert_eq!(quote_of("> > [!NOTE]\n> > more"), "> [!NOTE]\n> more");
}

#[test]
fn a_quotation_that_is_no_alert_is_as_it_was_written() {
    assert_eq!(quote_of("> quoted\n> again"), "quoted\nagain");
    assert_eq!(quote_of("> [x] a box\n> more"), "[x] a box\nmore");
    assert_eq!(alert_worded(""), None);
    assert_eq!(alert_worded("quoted"), None);
    assert_eq!(alert_worded("[!NOTE"), None);
}
