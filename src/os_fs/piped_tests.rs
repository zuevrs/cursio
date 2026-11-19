//! Text that is piped into a verb (b2825): Windows PowerShell 5.1 puts the mark of UTF-8 (EF BB BF) in front of what it pipes to a program when its output encoding is UTF-8, and a
//! message, a text to type, a list of files or the answer to `[y/N]` that begins with it is not the one that was meant. The readers of piped text take it off through `read_piped` and
//! `read_piped_line`; a Unix leaves the text as it is, as `drop_text_mark` does.

use super::{read_piped, read_piped_line};

/// What the mark leaves in front of a text on this system: nothing on Windows, where it is dropped, and the mark itself on a Unix, which does not tell it from a letter.
fn left_of_mark() -> &'static str {
    if cfg!(windows) { "" } else { "\u{feff}" }
}

#[test]
fn text_that_is_piped_in_is_read_past_the_mark_that_windows_powershell_puts_before_it() {
    let mark = left_of_mark();
    assert_eq!(read_piped(&mut "\u{feff}hello\r\nworld\r\n".as_bytes()).unwrap(), format!("{mark}hello\r\nworld\r\n"));
    assert_eq!(read_piped(&mut "hello\n".as_bytes()).unwrap(), "hello\n", "a text with no mark is as it came");
    assert_eq!(read_piped(&mut "".as_bytes()).unwrap(), "", "no text is no text");
    assert_eq!(read_piped(&mut "\u{feff}".as_bytes()).unwrap(), mark, "a mark and nothing else");
    // Only the one in front is the mark: the same letter later in the text is a letter of it.
    assert_eq!(read_piped(&mut "a\u{feff}b".as_bytes()).unwrap(), "a\u{feff}b");
    let failure = read_piped(&mut &[0xff_u8, 0xfe, 0x41][..]).unwrap_err();
    assert_eq!(failure.kind(), std::io::ErrorKind::InvalidData, "what is not text is what `read_to_string` says");
}

#[test]
fn a_line_that_is_piped_in_is_read_past_the_mark_and_keeps_its_line_end() {
    let mark = left_of_mark();
    assert_eq!(read_piped_line(&mut "\u{feff}y\r\nmore\n".as_bytes()).unwrap(), format!("{mark}y\r\n"));
    let mut two = "\u{feff}first\nsecond\n".as_bytes();
    assert_eq!(read_piped_line(&mut two).unwrap(), format!("{mark}first\n"));
    assert_eq!(read_piped_line(&mut two).unwrap(), "second\n", "the next line is the next line");
    assert_eq!(read_piped_line(&mut "".as_bytes()).unwrap(), "", "no answer is none");
    assert_eq!(read_piped_line(&mut "no\n".as_bytes()).unwrap(), "no\n");
}

/// The readers of what is piped in go through the two calls above, each as often as it reads: a place that reads the standard input by itself keeps the mark, and nothing in a test of the
/// helper says so. The sources are read, since the verbs read the real standard input, which no test of this program is given.
#[test]
fn every_reader_of_piped_text_takes_the_mark_off_through_the_call_that_does() {
    let source = |file: &str| std::fs::read_to_string(format!("{}/src/{file}", env!("CARGO_MANIFEST_DIR"))).unwrap_or_else(|error| panic!("{file}: {error}"));
    for (file, whole, lines) in [("control.rs", 2, 0), ("library_cmd.rs", 1, 0), ("screen.rs", 1, 0), ("plugin_cmd.rs", 0, 2), ("completions.rs", 0, 1)] {
        let text = source(file);
        assert_eq!(text.matches("os_fs::read_piped(").count(), whole, "{file}: the places that read a whole text from the standard input");
        assert_eq!(text.matches("os_fs::read_piped_line(").count(), lines, "{file}: the places that read a line from it");
    }
}
