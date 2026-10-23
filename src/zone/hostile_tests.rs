//! A zone is named by a person (the config's `zone`, `cursio schedule --zone`, the field of an Automation), so the name may be
//! in any script. A name that is not a zone is an error to read, never a panic.

use super::*;
use crate::testkit::hostile;

/// Names that put a letter of two, three or four bytes where the offset reader splits a four-byte word in two (`+aяa` is four
/// bytes after its sign, and the middle of the `я` is the place `split_at(2)` meant to cut).
const SPLIT_IN_A_LETTER: &[&str] = &["+aяa", "-aяa", "+日a", "-€5", "+a€", "UTC+aяa", "utc-日a", "+a\u{301}a", "+1\u{301}", "+\u{1f600}"];

#[test]
fn a_name_with_a_letter_across_the_place_where_digits_are_split_is_no_zone() {
    for name in SPLIT_IN_A_LETTER {
        let said = Zone::named(name).expect_err(name);
        assert!(said.contains("not a time zone"), "{name:?}: {said}");
    }
}

#[test]
fn an_offset_reader_that_is_given_a_letter_of_two_bytes_at_the_cut_says_nothing_and_does_not_cut_it() {
    for word in ["+aяa", "-日a", "+€5", "+a\u{301}a", "+я я", "+яя", "+日"] {
        assert_eq!(offset_word(word), None, "{word:?}");
    }
    // Four letters of ASCII that are an offset are still one.
    assert_eq!(offset_word("+0530"), Some(5 * 3600 + 30 * 60));
    assert_eq!(offset_word("-0330"), Some(-(3 * 3600 + 30 * 60)));
}

#[test]
fn every_hostile_text_is_a_zone_or_an_error_and_no_panic() {
    hostile::each_cut(8, |text, _| {
        let _ = Zone::named(text);
        let _ = Zone::named(&format!("+{text}"));
        let _ = Zone::named(&format!("-{text}"));
        let _ = Zone::named(&format!("UTC+{text}"));
        let _ = Zone::posix(text);
        let _ = Zone::posix(&format!("{text}3"));
    });
}
