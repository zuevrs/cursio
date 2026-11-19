//! The text that `cursio send PANE -` and `cursio agent prompt PANE -` take from standard input (the second pass of the audit `night_cli_contract`, line
//! ends): a shell of Windows ends a line with a carriage return and a line feed (the pipeline of PowerShell, `echo` and `type` of cmd), where a Unix ends
//! it with the line feed alone. What the server does with the text is `say_bytes` (a line end in the text is one Return) and then, unless `--no-enter` was
//! said, one Return of its own: a carriage return that stayed at the end of the text was a Return too many, and one that `--no-enter` said to leave out.

use crate::control::piped_text;

#[test]
fn the_line_end_of_a_piped_text_is_not_typed_as_a_return_whatever_the_system_writes_it_with() {
    for (piped, typed) in [
        ("hi\n", "hi"),
        // What PowerShell's `'hi' | cursio send 7 -` and cmd's `echo hi| cursio send 7 -` write.
        ("hi\r\n", "hi"),
        ("hi", "hi"),
        ("hi\r\n\r\n", "hi"),
        ("hi\n\n", "hi"),
        ("hi\r", "hi"),
        ("\r\n", ""),
        // The line between two is kept: the server types it as one Return, and a text of many lines is many.
        ("one\r\ntwo\r\n", "one\r\ntwo"),
        ("one\ntwo\n", "one\ntwo"),
        ("\u{43f}\u{440}\u{438}\u{432}\u{435}\u{442}\r\n", "\u{43f}\u{440}\u{438}\u{432}\u{435}\u{442}"),
    ] {
        assert_eq!(piped_text(piped.as_bytes()).unwrap(), typed, "{piped:?}");
    }
}

#[test]
fn a_piped_text_that_is_not_text_is_refused_in_words_and_not_typed() {
    let said = piped_text(&[0xff, 0xfe, 0x00, 0x80][..]).unwrap_err();
    assert_eq!(said, "cannot read what was piped in: it is not text that Cursio can read");
}
