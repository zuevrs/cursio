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
//! Case is not touched by `fold`: the callers lower-case as they always did. A place that holds a text one character for one (the palette's letters in order, the cells of a
//! terminal, the words of Settings) lower-cases each by `letter`, which is `char::to_lowercase` and one more thing: a sigma that ends a word is the sigma of the middle (b2728).

use icu_normalizer::ComposingNormalizerBorrowed;
use std::borrow::Cow;

mod way_back;
#[allow(unused_imports)]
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
    let folded = changed.unwrap_or(lowered);
    // The dotted capital of Turkish (`İ`) is made small as an `i` and a dot above (U+0307), and nobody who types `istanbul` has a key for the dot: it is let go once the whole text is
    // small and in the one form (b2728), so that `İstanbul` and `istanbul` are one word, in the text and in the query alike. A dot above on another letter is part of that letter.
    if folded.contains(DOT_ON_I) { folded.replace(DOT_ON_I, "i") } else { folded }
}

/// The `i` and the dot above that a dotted capital `İ` is made small as.
const DOT_ON_I: &str = "i\u{307}";

/// A name as the file holds it: its words joined by a dash, so that a run of spaces, tabs and line ends is ONE dash. The name that a person typed is kept as it was typed; this is the form it is cut
/// to for the name of a computer, of a task and of a pane, and, with `held`, the form two of them are compared in. It is one function so that the places that cut a name and the places that compare it cannot
/// come to hold it up differently.
pub fn dashed(text: &str) -> String {
    text.split_whitespace().collect::<Vec<_>>().join("-")
}

/// A name as the file compares names: `dashed`, in the one form of the letters (`lower`). The file finds a computer by it, for a rename and for every other change that names one, so two names that
/// have one form are one name to it, and a window that told them apart would let a person make two computers that the file cannot tell from each other.
pub fn held(text: &str) -> String {
    lower(&dashed(text))
}

/// A letter as the places that look at a text one character for one see it (the letters in order of the palette, the cells of a terminal, the words of Settings, which mark by the
/// place of a character and so cannot hold a whole text): the first character of `char::to_lowercase` (so `İ` is `i`), and the sigma that ends a word is the sigma that stands in the
/// middle of one (b2728: `ς` has no capital of its own, so a text of capitals made small by itself has `σ` where a word of small letters has `ς`).
pub fn letter(ch: char) -> char {
    match ch {
        '\u{3c2}' => '\u{3c3}',
        other => other.to_lowercase().next().unwrap_or(other),
    }
}

/// What a list that a person reads by names is put in order by, so that it stands as a Russian dictionary has it (his A1152g, «Да, как в словаре»; the tabs under `list_sort = "title"`, the heads
/// of the projects, the Files tree, the folders found as projects). `plain` is the name small and in the one form with `ё` read as `е`, so that `ёж` stands beside `еж` and not past every
/// word that starts with `я`; where two names read alike in `plain`, `exact` (the same name with its `ё` kept) puts the one without the `ё` first: `еж`, `ёж`, then `ела`, `ёлка`. Names that
/// differ only in case, or in the two spellings of `й` (one letter, or `и` and a breve), have one key, and a list keeps what stands alike in the order it had. Keys go by code point.
#[derive(Clone, Debug, Default, PartialEq, Eq, PartialOrd, Ord)]
pub struct OrderKey {
    plain: String,
    exact: String,
}

/// The `OrderKey` of one name. The name is made small by `to_lowercase` and put in the one form by `form`, and not by `lower`: that one lets go of the dot of a Turkish `İ` (b2728) so that a
/// search finds `İstanbul` by `istanbul`, and a list that goes by names would then stand it among the plain `i`s where it stood after all of them; the order of Latin, Turkish and German
/// names is what it was (`sidebar::text_folding_tests` pins it) and only `ё` and the spellings of `й` moved.
pub fn order_key(name: &str) -> OrderKey {
    let small = name.to_lowercase();
    // The change is taken first and `small` is moved after: the form that `form` gives borrows it until the match is over.
    let changed = match form(&small) {
        Cow::Borrowed(_) => None,
        Cow::Owned(folded) => Some(folded),
    };
    let exact = changed.unwrap_or(small);
    let plain = exact.replace('\u{451}', "\u{435}");
    OrderKey { plain, exact }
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
        // MENDED to the new fact (b2728): this was `i` and a dot above ("a capital that grows when it is made small is the same as it always was"); the dot is let go now.
        assert_eq!(lower("\u{130}"), "i", "the dotted capital is made small as the i that it is");
    }

    /// b2728: a letter that is made small alone is what `char::to_lowercase` says, and a sigma that ends a word is the sigma that stands in the middle of one (the capital one is already).
    #[test]
    fn a_letter_is_made_small_alone_and_the_two_small_sigmas_are_one() {
        assert_eq!(letter('\u{3c2}'), '\u{3c3}', "the sigma that ends a word is the sigma");
        assert_eq!(letter('\u{3a3}'), '\u{3c3}', "and so is the capital one");
        for (capital, small) in [('A', 'a'), ('\u{419}', '\u{439}'), ('\u{130}', 'i'), ('\u{1c5}', '\u{1c6}'), ('\u{df}', '\u{df}'), ('\u{3c3}', '\u{3c3}'), ('1', '1')] {
            assert_eq!(letter(capital), small, "{capital:?}");
        }
    }

    /// b2728: the dotted capital of Turkish is the `i` of whoever types `istanbul`: made small it is an `i` and a dot above, and the dot is let go, in the text and in the query alike;
    /// a dot above that is on another letter is part of that letter, and one that is alone is itself.
    #[test]
    fn the_dotted_capital_is_made_small_as_the_i_that_it_is_and_the_dot_is_not_kept() {
        assert_eq!(lower("\u{130}stanbul"), "istanbul");
        assert_eq!(lower("\u{130}STANBUL"), lower("istanbul"), "in capitals too");
        assert_eq!(lower("I\u{307}stanbul"), "istanbul", "a capital I and a dot above, written apart");
        assert_eq!(lower("i\u{307}"), "i");
        assert_eq!(lower("\u{307}"), "\u{307}", "a dot above that no letter takes up stays what it is");
        assert_eq!(lower("A\u{307}"), "\u{227}", "the dot of another letter is a part of it");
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

    /// His A1152g, «Да, как в словаре»: `ё` is read as `е` for the first look and stands right after it where the rest is the same; the case and the spellings of one letter are one key.
    #[test]
    fn the_order_key_reads_yo_as_ye_first_and_keeps_it_after_ye_where_the_rest_is_the_same() {
        // еж, Еж, ёж, ела, ёлка
        let (ye, ye_capital, yo, ela, yolka) = ("\u{435}\u{436}", "\u{415}\u{436}", "\u{451}\u{436}", "\u{435}\u{43b}\u{430}", "\u{451}\u{43b}\u{43a}\u{430}");
        assert_eq!(order_key(ye), order_key(ye_capital), "the case is not part of the key");
        assert!(order_key(ye) < order_key(yo), "`еж` stands before `ёж`");
        assert!(order_key(yo) < order_key(ela), "`ёж` stands before `ела`: the first look reads it as `еж`");
        assert!(order_key(ela) < order_key(yolka), "`ела` stands before `ёлка`");
        for (what, one, other) in SPELLINGS {
            assert_eq!(order_key(one), order_key(other), "{what}: the two spellings are one key");
        }
        assert_eq!(order_key(""), OrderKey::default(), "the empty name is the smallest, and the key of a heading that has no name of its own");
    }

    /// The order of what is not Russian is what it was: the small name by code point (`İ` is an `i` and a dot above, which stands after every plain `i`, as the sidebar pins it).
    #[test]
    fn the_order_key_of_a_name_with_no_yo_is_the_small_name_as_the_lists_always_had_it() {
        for name in ["Istanbul", "\u{130}stanbul", "STRASSE", "Stra\u{df}e", "\u{1e9e}", "Zebra", "caf\u{e9}", "plain 123"] {
            assert_eq!(order_key(name).plain, name.to_lowercase(), "{name:?}");
        }
        assert!(order_key("Izmir") < order_key("\u{130}stanbul"), "the dotted capital stands after every plain `i`");
    }
}

#[cfg(test)]
#[path = "fold/held_tests.rs"]
mod held_tests;
