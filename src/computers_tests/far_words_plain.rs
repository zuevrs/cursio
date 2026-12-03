//! What a far end says when ssh ends (`remote::explain`) is shown in a window and printed on a terminal, `cursio doctor --machines` and every command that takes
//! `--machine` among them. A far end writes what it likes there (the startup file of a login, a program that is not ours), so no mark in it may be one that a terminal
//! reads: an escape sets the title of a window or clears its screen, and a mark that turns the text round makes the end of a line read as its beginning.

use crate::remote::explain;

/// The characters of `text` that a terminal or a line of text would read as more than a letter: every control character but the line end, and the marks that turn text round.
fn marks_in(text: &str) -> Vec<char> {
    text.chars().filter(|ch| (ch.is_control() && *ch != '\n') || crate::wire::is_turning(*ch)).collect()
}

#[test]
fn what_a_far_end_wrote_before_ssh_ended_has_no_mark_in_it_that_a_terminal_reads() {
    let said = "\u{1b}]0;a new title\u{7}\u{1b}[2Jconnect to host box port 22: Connection refused\r\nsecond\tline\u{9b}31m \u{202e}back\u{0}\n";
    let told = explain(said, "me@box");
    assert!(marks_in(&told).is_empty(), "{told:?}");
    // The words stay, with a space where a control character was, the words of a sequence that a terminal acts on go with it, and the explanation after them is still given.
    assert!(told.contains("connect to host box port 22: Connection refused"), "{told:?}");
    assert!(told.contains("second line"), "{told:?}");
    assert!(!told.contains("a new title") && !told.contains("31m"), "{told:?}");
    assert!(told.contains("me@box cannot be reached"), "{told:?}");
}

#[test]
fn what_ssh_says_in_plain_words_is_told_as_it_was_and_its_line_ends_stay() {
    let told = explain("ssh: connect to host box port 22: Connection refused\n\nno second line\u{2026} \u{e9}\u{44b}\n", "me@box");
    assert!(told.starts_with("connect to host box port 22: Connection refused\nno second line\u{2026} \u{e9}\u{44b}\n\n"), "{told:?}");
}
