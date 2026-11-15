//! What a call printed when it was bytes and not text (b1812): `head -c 96 /bin/ls` and `cat /bin/ls` print a program, and a card that showed its lines showed boxes and a line of
//! replacement marks. `binary_words` says when that is what a call printed and gives the one line that stands in the place of the lines; the card's drawing is
//! `chat_ui/window_tests/binary_and_slash.rs`.

use super::*;

fn out(lines: &[&str]) -> Vec<Detail> {
    lines.iter().map(|line| Detail::Output((*line).to_string())).collect()
}

#[test]
fn a_nul_makes_what_a_call_printed_bytes_and_the_line_says_how_many() {
    // 5 bytes, the break between the lines, and 2 bytes.
    assert_eq!(binary_words(&out(&["ab\0cd", "e\0"])).as_deref(), Some("binary output, 8 bytes"));
    // One NUL is enough, in the middle of words that read well: no text has one.
    let (first, second) = ("a long line of words that read well", "and one more\0 of them");
    assert_eq!(binary_words(&out(&[first, second])), Some(format!("binary output, {} bytes", first.len() + 1 + second.len())));
    assert_eq!(binary_words(&out(&["\0"])).as_deref(), Some("binary output, 1 byte"));
}

#[test]
fn more_than_a_quarter_of_marks_makes_it_bytes_and_a_quarter_or_less_does_not() {
    // What a reader that does not know the bytes makes of them: replacement marks, three bytes each, among a few letters.
    let line = format!("{}{}", "\u{fffd}".repeat(40), "x".repeat(20));
    assert_eq!(binary_words(&out(&[&line])), Some(format!("binary output, {} bytes", 40 * 3 + 20)));
    // Control marks are marks as the replacement marks are.
    assert!(binary_words(&out(&["\u{1}\u{2}\u{3}\u{7}abcd"])).is_some());
    // One in four is text, one in three is not.
    assert_eq!(binary_words(&out(&["abc\u{fffd}"])), None);
    assert!(binary_words(&out(&["ab\u{fffd}"])).is_some());
    // A stray replacement mark in a line of words is text.
    assert_eq!(binary_words(&out(&["caf\u{e9} \u{fffd} au lait, and a few more words so that the mark is a small part of the line"])), None);
}

#[test]
fn text_stays_text_whatever_it_is_dressed_in() {
    // Colours and the moves of a cursor are no marks; a tab, a break and the return of a progress bar are none either.
    assert_eq!(binary_words(&out(&["\u{1b}[31merror\u{1b}[0m: it failed", "\u{1b}[2K\u{1b}[1Gprogress 40%\rprogress 100%"])), None);
    assert_eq!(binary_words(&out(&["a\tb\t\tc", "", "  "])), None);
    // Other scripts and emoji are text.
    assert_eq!(binary_words(&out(&["\u{65e5}\u{672c}\u{8a9e}\u{306e}\u{30c6}\u{30ad}\u{30b9}\u{30c8} \u{1f642} \u{f1} \u{fc}"])), None);
    // Nothing printed, and no line of output at all (a code, lines left out), is none that was bytes.
    assert_eq!(binary_words(&[]), None);
    assert_eq!(binary_words(&[Detail::Exit(1), Detail::Left(40)]), None);
    assert_eq!(binary_words(&out(&[""])), None);
}

#[test]
fn only_the_lines_of_output_are_read_and_the_size_has_its_thousands_told_apart() {
    // The code and the note of the lines left out are no bytes of it: 2 bytes, 3 bytes and the break between them.
    let held = vec![Detail::Output("\0\0".into()), Detail::Left(300), Detail::Output("\u{fffd}".into()), Detail::Exit(1)];
    assert_eq!(binary_words(&held).as_deref(), Some("binary output, 6 bytes"));
    let big = vec![Detail::Output(format!("\0{}", "a".repeat(1233)))];
    assert_eq!(binary_words(&big).as_deref(), Some("binary output, 1,234 bytes"));
}
