//! Edges of the decoder and the list of this module that the first tests did not reach: which end of a command is the first one, an Escape that may be
//! the start of a paste's end, and a list that has no row to choose.

use super::*;

#[test]
fn a_command_that_ends_with_the_string_terminator_is_not_ended_by_a_bell_typed_after_it() {
    // A terminal's answer to a question about its colours ends with Escape and a backslash. What the person typed while it came, with a Control-G among it,
    // is in the same read, and it is theirs: the bell was not the end of the command.
    let mut decoder = Decoder::default();
    assert_eq!(
        decoder.feed(b"\x1b]11;rgb:0000/0000/0000\x1b\\abc\x07"),
        [Key::Char('a'), Key::Char('b'), Key::Char('c'), Key::Ctrl('g')]
    );
}

#[test]
fn a_pause_in_a_paste_after_an_escape_is_not_the_escape_key() {
    let mut decoder = Decoder::default();
    // The read ends on an Escape: it may be the start of the end of the paste, so it is held, and a paste is being read, not a key.
    assert_eq!(decoder.feed(b"\x1b[200~ab\x1b"), []);
    assert!(!decoder.waiting());
    // Nothing came for a moment. That is a slow paste and not a lone Escape that nothing follows: no key is made of it.
    assert_eq!(decoder.quiet(), []);
    assert_eq!(decoder.feed(b"[201~"), [Key::Paste("ab".to_string())]);
    // And when the rest of the text comes after the pause, the Escape is the text's own and is in it.
    assert_eq!(decoder.feed(b"\x1b[200~ab\x1b"), []);
    assert_eq!(decoder.quiet(), []);
    assert_eq!(decoder.feed(b"[Ac\x1b[201~"), [Key::Paste("ab\x1b[Ac".to_string())]);
    // Outside a paste a lone Escape is still the key.
    assert_eq!(decoder.feed(b"\x1b"), []);
    assert_eq!(decoder.quiet(), [Key::Esc]);
}
