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
