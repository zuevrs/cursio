//! Hostile words on the command line (check 7 of the audit): one that is not UTF-8, an empty one, one of a megabyte, `--` in the middle.
//! Before the mend `std::env::args` panicked at the first word that was not text, for each of the 179 leaves, with the code 101.

use crate::cli_words;
use std::ffi::OsString;
#[cfg(unix)]
use std::os::unix::ffi::OsStringExt;

#[cfg(unix)]
fn os(bytes: &[u8]) -> OsString {
    OsString::from_vec(bytes.to_vec())
}

#[test]
fn a_command_line_of_text_is_read_as_it_was_written() {
    let read = cli_words(["ps", "--json", "ünï", ""].iter().map(OsString::from)).unwrap();
    assert_eq!(read, ["ps", "--json", "ünï", ""]);
    assert_eq!(cli_words(std::iter::empty()).unwrap(), Vec::<String>::new());
}

#[cfg(unix)]
#[test]
fn a_word_that_is_not_utf8_is_told_with_its_place_and_does_not_panic() {
    // `\xff` is no byte of UTF-8; a name from another system's disk comes out of a shell's glob like this.
    let said = cli_words([os(b"read"), os(b"\xff\xfe"), os(b"-n")].into_iter()).unwrap_err();
    assert_eq!(said, "word 2 of the command line is not valid UTF-8: its byte 1 is 0xff");
    // The text before the byte is what a person finds the word by.
    let said = cli_words([os(b"open"), os(b"/tmp/caf\xe9.txt")].into_iter()).unwrap_err();
    assert_eq!(said, "word 2 of the command line is not valid UTF-8: its byte 9 is 0xe9, after \"/tmp/caf\"");
    // The first word that is not text is the one that is told, wherever it stands; a cut character at the end is not text either.
    let said = cli_words([os(b"ok"), os(b"\xe2\x82"), os(b"\xff")].into_iter()).unwrap_err();
    assert!(said.starts_with("word 2 "), "{said}");
    assert!(!said.contains("os error") && !said.contains("panicked"), "{said}");
}

#[cfg(unix)]
#[test]
fn a_word_that_is_not_text_and_a_megabyte_long_is_told_in_a_few_words() {
    let mut huge = vec![b'a'; 1 << 20];
    huge.push(0xff);
    let said = cli_words([os(b"send"), OsString::from_vec(huge)].into_iter()).unwrap_err();
    assert!(said.len() < 200, "{} bytes of message for one bad word", said.len());
    assert!(said.starts_with("word 2 of the command line is not valid UTF-8: its byte 1048577 is 0xff, after \"aaaa"), "{said}");
}

#[test]
fn an_empty_word_a_megabyte_of_text_and_the_dashes_are_words_like_any_other() {
    let huge = "a".repeat(1 << 20);
    let read = cli_words(["send", "--", "--json", "", huge.as_str()].iter().map(OsString::from)).unwrap();
    assert_eq!(read.len(), 5);
    assert_eq!(read[1], "--");
    assert_eq!(read[3], "");
    assert_eq!(read[4].len(), 1 << 20);
}
