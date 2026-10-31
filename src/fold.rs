//! One way to write a text, so that two spellings of one letter are one (his word of 2026-10-30, backlog b383: search that finds the
//! short i with its breve as the letter and its mark, and not otherwise).
//!
//! A letter with an accent can be written as ONE character or as the letter and a mark put on it: `й` is U+0439 or `и` and U+0306,
//! `é` is U+00E9 or `e` and U+0301, a Hangul syllable is one character or its three jamo. They look the same, and a person cannot tell which
//! one a file name or a line of a session has (the keyboard writes the first; the names of files that came from an older disk, from a
//! download or from another program are often the second). A search that holds the characters up one against the other finds neither by
//! the other. Here both sides go into Unicode's NFC before they are held up.
//!
//! Most places that look for a person's words only need `lower` (the text made small and in the one form, the query and each text through the
//! same call). The places that draw the letters they found in the accent (`palette::fuzzy`, the marks of a file) need the way back from the
//! folded text to the text that is shown, so that what is drawn in the accent is the person's own characters, never the half of a letter and
//! its mark: that is `fold` and `Folded::original_chars`, in `way_back`, which only the window has. The one crate that does the normalising
//! (`icu_normalizer`, which the window's other libraries have in the build already) is named in this folder and nowhere else.
//!
//! Case is not touched by `fold`: the callers lower-case as they always did.

use icu_normalizer::ComposingNormalizerBorrowed;
use std::borrow::Cow;

#[cfg(feature = "gui")]
mod way_back;
#[cfg(feature = "gui")]
pub use way_back::fold;

/// NFC, from the data that is compiled in: a value that is two references, so it costs nothing to have one at each call.
const NFC: ComposingNormalizerBorrowed<'static> = ComposingNormalizerBorrowed::new_nfc();

/// `text` in the one form (NFC): the text itself, borrowed and not copied, when it is plain ASCII or is in the form already (nearly every path and
/// command), so a text that needs no folding costs one look at it. The ranking of the palette takes its texts through this (it is built in the
/// headless shape too, for the search of plugins, which has no way back to the text as it was given and needs none: it draws no letters).
pub fn form(text: &str) -> Cow<'_, str> {
    if text.is_ascii() { Cow::Borrowed(text) } else { NFC.normalize(text) }
}

/// `text` made small and in the one form: what a place that looks for a person's words holds up on both sides, the query and each text through
/// this one call, so that a letter written as itself and the same letter written as a letter and its mark are one letter. A text that is plain
/// ASCII, or is in the form already, costs no copy beyond the lower-casing it always had.
pub fn lower(text: &str) -> String {
    let lowered = text.to_lowercase();
    // The change is taken first and `lowered` is moved after: the form that `form` gives borrows it until the match is over.
    let changed = match form(&lowered) {
        Cow::Borrowed(_) => None,
        Cow::Owned(folded) => Some(folded),
    };
    changed.unwrap_or(lowered)
}

/// Pairs of two spellings of one letter, for the tests of every place that matches text (the table of `testkit::text_folding_pairs` has the
/// longer words and the clusters; these are the letters of the task, each alone): what it is, one spelling, the other. The first is the one
/// character where there is one.
#[cfg(test)]
pub(crate) const SPELLINGS: &[(&str, &str, &str)] = &[
    ("short i with its breve", "\u{439}", "\u{438}\u{306}"),
    ("e with an acute", "\u{e9}", "e\u{301}"),
    ("yo", "\u{451}", "\u{435}\u{308}"),
    ("a Hangul syllable and its three jamo", "\u{d55c}", "\u{1112}\u{1161}\u{11ab}"),
    ("a with a ring and an acute, two marks", "\u{1fb}", "a\u{30a}\u{301}"),
];

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lower_makes_a_text_small_and_puts_both_spellings_of_a_letter_in_one_form() {
        assert_eq!(lower("Plain ASCII"), "plain ascii");
        assert_eq!(lower("\u{419}\u{43e}\u{434}"), "\u{439}\u{43e}\u{434}", "a capital is its small letter");
        assert_eq!(lower("\u{418}\u{306}\u{43e}\u{434}"), lower("\u{439}\u{43e}\u{434}"), "the letter and its mark is the one character");
        assert_eq!(lower("E\u{301}COLE"), "\u{e9}cole");
        assert_eq!(lower(""), "");
        assert_eq!(lower("\u{301}"), "\u{301}", "a mark that no letter takes up stays what it is");
        assert_eq!(lower("\u{130}"), "i\u{307}", "a capital that grows when it is made small is the same as it always was");
    }

    #[test]
    fn the_form_is_the_text_itself_where_it_needs_no_folding_and_a_copy_where_it_does() {
        for text in ["", "plain ascii 123", "\u{439}\u{438}\u{43e}", "\u{e9}t\u{e9}", "\u{d55c}\u{ad6d}"] {
            let put = form(text);
            assert!(matches!(put, Cow::Borrowed(_)), "{text:?} was copied");
            assert_eq!(put.as_ptr(), text.as_ptr(), "{text:?} is the text itself");
        }
        assert!(matches!(form("e\u{301}"), Cow::Owned(_)));
        for (what, one, other) in SPELLINGS {
            assert_eq!(form(one), form(other), "{what}: the two are one text in the form");
        }
    }

    #[test]
    fn every_spelling_of_the_table_is_one_text_when_it_is_made_small() {
        for (what, one, other) in SPELLINGS {
            assert_eq!(lower(one), lower(other), "{what}");
            assert_ne!(lower(one), lower("x"), "{what}: and nothing else is");
        }
    }
}
