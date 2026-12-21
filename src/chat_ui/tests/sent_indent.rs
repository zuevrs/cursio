//! A message goes as it was written, less the blank lines and the spaces around it, with the spaces that begin its first line of words kept (`view_draft::with_indent`). `trim` took them
//! off that line and left them on the rest, so a block that was pasted in from the middle of a file (a function of Python, a block of YAML, a diff) went to the agent with its first
//! line out of line with the others.

use crate::chat_ui::view_draft::with_indent;

#[test]
fn the_indent_of_the_first_line_of_words_stays_and_the_blank_space_around_the_message_does_not() {
    // (what the field held, what goes to the agent)
    let table = [
        ("    def f():\n        return 1\n", "    def f():\n        return 1"),
        ("\n\n  - one\n  - two  \n\n", "  - one\n  - two"),
        ("\t\tfn main() {}", "\t\tfn main() {}"),
        ("plain words", "plain words"),
        ("  plain words  ", "  plain words"),
        ("  \n  words after a line of spaces", "  words after a line of spaces"),
        ("\r\n    crlf block\r\n      deeper\r\n", "    crlf block\r\n      deeper"),
        ("   ", ""),
        ("\n \n", ""),
        ("", ""),
    ];
    for (field, sent) in table {
        assert_eq!(with_indent(field), sent, "{field:?}");
    }
}

#[test]
fn a_message_that_begins_with_a_mark_that_an_agent_reads_as_its_own_command_goes_without_its_indent() {
    for (field, sent) in [("  /model", "/model"), (" \t/compact now ", "/compact now"), ("  !ls -la", "!ls -la"), ("    # remember this", "# remember this"), ("\n  /new\n", "/new")] {
        assert_eq!(with_indent(field), sent, "{field:?}");
    }
    // A mark in the middle of the line is the person's own words.
    assert_eq!(with_indent("  see /model for it"), "  see /model for it");
}

#[test]
fn the_words_of_a_reply_to_several_threads_are_said_as_the_typed_way_says_them() {
    // (what the sheet's text area held, what each Thread is told): an example with a quote and a fence keeps the indent of its first line, and a mark of the agent's own screen goes without it.
    let table = [
        ("\n\n    status: done\n    > the old format\n\n    ```\n    ok\n    ```\n", "    status: done\n    > the old format\n\n    ```\n    ok\n    ```"),
        ("  - one\n  - two  \n", "  - one\n  - two"),
        ("  plain words  ", "  plain words"),
        ("  /model", "/model"),
        ("   ", ""),
    ];
    for (typed, told) in table {
        assert_eq!(crate::chat_ui::reply_as_said(typed), told, "{typed:?}");
    }
}

#[test]
fn an_indent_that_is_not_made_of_spaces_and_tabs_is_not_kept() {
    assert_eq!(with_indent("\u{a0}\u{a0}words"), "words", "a non-breaking space is no indent");
    assert_eq!(with_indent("\u{3000}words"), "words");
}
