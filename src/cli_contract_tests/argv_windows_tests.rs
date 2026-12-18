//! A word that is not text, on Windows. A word there is 16-bit units, and one that is not text holds half of a pair with no other half: it is told by its character, where a Unix tells a word that is not
//! UTF-8 by its byte (`a_word_that_is_not_utf8_is_told_with_its_place_and_does_not_panic` in `argv_tests`, which only a Unix runs). The place is where that half stands, whatever else the word holds.

use crate::cli_words;
use std::ffi::OsString;
use std::os::windows::ffi::OsStringExt as _;

/// A word that is `before`, half of a pair, and `after`.
fn broken(before: &str, after: &str) -> OsString {
    let mut units: Vec<u16> = before.encode_utf16().collect();
    units.push(0xD800);
    units.extend(after.encode_utf16());
    OsString::from_wide(&units)
}

fn told(words: Vec<OsString>) -> String {
    cli_words(words.into_iter()).unwrap_err()
}

#[test]
fn a_word_that_is_not_text_is_told_with_its_place_and_does_not_panic() {
    let said = told(vec![OsString::from("read"), broken("", ""), OsString::from("-n")]);
    assert_eq!(said, "word 2 of the command line is not valid Unicode: its character 1 is half of a pair");
    // The text before the half is what a person finds the word by.
    let said = told(vec![OsString::from("open"), broken("caf", "e.txt")]);
    assert_eq!(said, "word 2 of the command line is not valid Unicode: its character 4 is half of a pair, after \"caf\"");
    // The first word that is not text is the one that is told, wherever it stands.
    let said = told(vec![OsString::from("ok"), broken("a", ""), broken("", "")]);
    assert!(said.starts_with("word 2 "), "{said}");
    assert!(!said.contains("os error") && !said.contains("panicked"), "{said}");
}

#[test]
fn a_word_that_is_not_text_and_a_megabyte_long_is_told_in_a_few_words() {
    let said = told(vec![OsString::from("send"), broken(&"a".repeat(1 << 20), "")]);
    assert!(said.len() < 200, "{} bytes of message for one bad word", said.len());
    assert!(said.starts_with("word 2 of the command line is not valid Unicode: its character 1048577 is half of a pair, after \"aaaa"), "{said}");
}

#[test]
fn the_place_is_where_the_half_of_a_pair_stands_and_not_where_a_replacement_character_that_was_typed_stands() {
    // A name that was damaged on its way holds the replacement character itself, which is text: before the mend the place was that character's, and the half was not told.
    let said = told(vec![OsString::from("open"), broken("\u{FFFD}x", "")]);
    assert_eq!(said, "word 2 of the command line is not valid Unicode: its character 3 is half of a pair, after \"\u{FFFD}x\"");
    let said = told(vec![OsString::from("open"), broken("a\u{FFFD}b\u{FFFD}", "z")]);
    assert_eq!(said, "word 2 of the command line is not valid Unicode: its character 5 is half of a pair, after \"a\u{FFFD}b\u{FFFD}\"");
    // A word that is only that character is text, and is read as it is.
    let read = cli_words([OsString::from("open"), OsString::from("\u{FFFD}")].into_iter()).unwrap();
    assert_eq!(read, ["open", "\u{FFFD}"]);
}
