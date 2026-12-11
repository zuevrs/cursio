//! What the matcher of the find bars does with the table of pairs under the switches (the audit `night_text_folding_and_unicode_search`): which pairs a text says under each of the four
//! ways the words are read (letters as typed, capitals counting, a whole word, a pattern), that the places of a text that says them lie on the edges of letters of the text as it was written,
//! and where the two things a bar asks of the matcher (`says`: the line has the words; `spans`: where) differ.

use super::*;
use crate::testkit::text_folding_pairs::{self as pairs, Outcome, Pair};

const PLAIN: Options = Options { case: false, word: false, regex: false };
const CASE: Options = Options { case: true, word: false, regex: false };
const WORD: Options = Options { case: false, word: true, regex: false };
const PATTERN: Options = Options { case: false, word: false, regex: true };

/// What a bar finds of a pair: the text is found when `says` reads the words in it, and what the bar lights is what `spans` gives.
fn found(options: Options, pair: &Pair) -> Outcome {
    let matcher = Matcher::new(pair.query, options);
    let places = matcher.spans(pair.text);
    if matcher.says(pair.text) { Outcome::found(places) } else { Outcome::not_found() }
}

/// The table is held against the matcher under each switch: a line for each, `Y` found and `-` not, and the pairs where it is not what a reader expects.
#[test]
fn the_pairs_are_found_as_they_were_with_the_letters_as_typed() {
    let golden = "YYY--YYY-YYYY--YYY--Y-YYYYYYYYYYYYY---YY-Y-YY-YYYYYYY--YY--";
    let deviations = [
        "flag_across_two_flags",
        "zero_width_space_in_a_word",
        "no_break_space_typed_as_space",
    ];
    pairs::run("find kit, letters as typed", golden, &deviations, |pair| found(PLAIN, pair));
}

/// MENDED (b4368): a letter written as a letter and its mark apart is the one letter here as under the first switch, so the two Korean pairs (a syllable and its three jamo) are found now.
#[test]
fn the_pairs_are_found_as_they_were_where_capitals_count() {
    let golden = "---------Y--Y------------------YYY---------YY-YYYYYYY--YY--";
    let deviations = [
        "ru_capital_for_small",
        "ru_small_for_capital",
        "ru_yo_both_cases",
        "ru_short_i_one_letter",
        "ru_short_i_two_in_text",
        "ru_short_i_two_in_query",
        "tr_dotted_capital_for_i",
        "tr_i_for_dotted_capital",
        "tr_capital_i_for_small_i",
        "de_sharp_s_itself",
        "de_capital_sharp_s",
        "de_umlaut_case",
        "el_final_sigma_for_capital",
        "el_capital_for_final_sigma",
        "el_medial_and_final_sigma",
        "ka_capital_for_small",
        "ka_small_for_capital",
        "hy_capital_for_small",
        "vi_stacked_capital",
        "vi_stacked_apart_in_text",
        "vi_stacked_apart_in_query",
        "fullwidth_case",
        "dz_capital_for_titlecase",
        "roman_numeral_case",
        "circled_letter_case",
        "flag_across_two_flags",
        "zero_width_space_in_a_word",
        "no_break_space_typed_as_space",
    ];
    pairs::run("find kit, capitals count", golden, &deviations, |pair| found(CASE, pair));
}

/// MENDED (b4368): a letter written as a letter and its mark apart is the one letter here as under the first switch, so the short i with its breve (both ways), the Vietnamese letter with its two marks
/// apart (both ways) and a Korean word written in jamo are found now. A syllable that is only the first of a longer word is still no whole word.
#[test]
fn the_pairs_are_found_as_they_were_where_the_words_stand_by_themselves() {
    let golden = "YYY--YYY-YYYY--YYY--Y-YYYYYYYYY--YY---YY-Y-YY-YYYYYYY--YY--";
    let deviations = [
        "ko_syllable_prefix",
        "ko_jamo_query_for_syllables",
        "flag_across_two_flags",
        "zero_width_space_in_a_word",
        "no_break_space_typed_as_space",
    ];
    pairs::run("find kit, a whole word", golden, &deviations, |pair| found(WORD, pair));
}

#[test]
fn the_pairs_are_found_as_they_were_where_the_words_are_a_pattern() {
    // MENDED to the new fact: a pattern reads the text in the one form, as the words do (`a_pattern_reads_a_letter_and_its_mark_apart_as_the_one_letter`), so the six pairs that are the
    // same letters written two ways (a short i, stacked marks, jamo and syllables) are found, as a person expects; they leave the list of the pairs where the reader and the surface differ.
    let golden = "YYY--YYY-Y--Y--YYY--Y-YYYYYYYYYYYYY---YY-Y-YY-YYYYYYY--YY--";
    let deviations = [
        "tr_dotted_capital_for_i",
        "tr_i_for_dotted_capital",
        "flag_across_two_flags",
        "zero_width_space_in_a_word",
        "no_break_space_typed_as_space",
    ];
    pairs::run("find kit, a pattern", golden, &deviations, |pair| found(PATTERN, pair));
}

/// A pattern reads the text in the one form, as the other three ways do: the letter written as a letter and its mark apart is one character to `.`, and a pattern that is typed with the mark apart
/// finds the letter written as one. Before, the pattern read the text as it was written, so `^caf.$` did not find `cafe` with its accent apart and plain words did.
#[test]
fn a_pattern_reads_a_letter_and_its_mark_apart_as_the_one_letter() {
    let apart = "cafe\u{301}";
    let one = "caf\u{e9}";
    let whole_word = Options { word: true, regex: true, ..Options::default() };
    for options in [PATTERN, whole_word] {
        assert!(Matcher::new("^caf.$", options).says(apart), "{options:?}: the letter and its accent are one character to the dot");
        assert!(Matcher::new("^caf.$", options).says(one), "{options:?}: and as one character they are one still");
        assert!(Matcher::new("^caf\u{e9}$", options).says(apart), "{options:?}: the pattern writes the letter as one and the text writes it apart");
        assert!(Matcher::new("^cafe\u{301}$", options).says(one), "{options:?}: the pattern writes it apart and the text writes it as one");
        assert!(!Matcher::new("^cafe$", options).says(apart), "{options:?}: `cafe` is not `cafe` with an accent");
    }
    assert!(Matcher::new("caf", PATTERN).says(apart), "the letters before the one with its mark are found as they were");
    // The places are read from the text as it was written, as under the other ways: a text that says the words and has no place for them is lit as a whole line.
    assert!(Matcher::new("^caf.$", PATTERN).spans(apart).is_empty());
}

/// A sigma that ends a word is the one that a capital of it makes small at the end of a word and not elsewhere: the words `οδος` say `ΟΔΟΣ`, and the places are the letters of that word.
#[test]
fn a_sigma_that_ends_a_word_is_a_place_in_a_text_that_has_the_other_one() {
    let word = "\u{3bf}\u{3b4}\u{3bf}\u{3c2}";
    let capitals = "\u{39f}\u{394}\u{39f}\u{3a3}";
    let sisyphus = "\u{3c3}\u{3af}\u{3c3}\u{3c5}\u{3c6}\u{3bf}\u{3c2}";
    let sisyphus_capitals = "\u{3a3}\u{38a}\u{3a3}\u{3a5}\u{3a6}\u{39f}\u{3a3}";
    for (query, text) in [(word, capitals), (capitals, word), (sisyphus, sisyphus_capitals), (sisyphus_capitals, sisyphus)] {
        for options in [PLAIN, WORD] {
            let matcher = Matcher::new(query, options);
            assert!(matcher.says(text), "{text:?} says {query:?} under {options:?}");
            assert_eq!(matcher.spans(text), vec![0..text.len()], "{query:?} in {text:?} under {options:?}: the whole word is the place");
        }
    }
}

/// Where the words have a sigma of the middle of a word at the end of one, the text that is made small as a whole (`says`) keeps the two sigmas apart, and the places, which read one letter for
/// one (`fold::letter`: the sigma that ends a word is the sigma), do not. Pinned as it stands: whether a person who types the middle sigma at the end of a word should find the final one is
/// for him.
#[test]
fn a_middle_sigma_typed_at_the_end_of_a_word_is_a_place_and_is_not_said() {
    let typed = "\u{3bf}\u{3b4}\u{3bf}\u{3c3}";
    let text = "\u{3bf}\u{3b4}\u{3bf}\u{3c2}";
    let matcher = Matcher::new(typed, PLAIN);
    assert!(!matcher.says(text), "the text is made small as a whole: its last sigma stays the final one");
    assert_eq!(matcher.spans(text), vec![0..text.len()], "the places are read one letter for one");
}

/// A text that `says` the words has a place for them when the text and the words are both written as whole letters (a letter and its mark apart are the other spelling).
#[test]
fn a_text_that_says_the_words_has_a_place_when_both_are_written_as_whole_letters() {
    let mut bare = Vec::new();
    for options in [PLAIN, CASE, WORD] {
        for pair in pairs::PAIRS.iter().chain(pairs::SPELLINGS) {
            let whole = |text: &str| crate::fold::form(text) == text;
            if !whole(pair.text) || !whole(pair.query) {
                continue;
            }
            let matcher = Matcher::new(pair.query, options);
            if matcher.says(pair.text) && matcher.spans(pair.text).is_empty() {
                bare.push(format!("{} ({options:?})", pair.name));
            }
        }
    }
    assert!(bare.is_empty(), "said and no place: {bare:#?}");
}

/// The pairs that the matcher says and has no place for are the ones where one side writes a letter and its mark apart and the other as one character (the places read the text one character for one, so a
/// place cannot begin or end between a letter and its mark). The bars that light places light the whole line then (`peek/find.rs`, `preview/find.rs`). Pinned as it stands.
#[test]
fn the_pairs_that_are_said_and_have_no_place_are_the_ones_with_a_letter_and_its_mark_apart() {
    let bare: Vec<&str> = pairs::PAIRS
        .iter()
        .filter(|pair| {
            let matcher = Matcher::new(pair.query, PLAIN);
            matcher.says(pair.text) && matcher.spans(pair.text).is_empty()
        })
        .map(|pair| pair.name)
        .collect();
    assert_eq!(bare, ["ru_short_i_two_in_text", "vi_stacked_apart_in_text", "ko_syllable_query_for_jamo"]);
}

/// The three ways that read letters one for one, which a letter and its mark apart must be read the same under (b4368).
const WAYS: [(&str, Options); 3] = [("letters as typed", PLAIN), ("capitals count", CASE), ("a whole word", WORD)];

/// Whether every place that `matcher` gives for `text` begins and ends between whole letters.
fn places_are_whole_letters(matcher: &Matcher, text: &str) -> bool {
    matcher.spans(text).iter().all(|place| crate::graphemes::is_edge(text, place.start) && crate::graphemes::is_edge(text, place.end))
}

/// A letter that is one character and the same letter written as a letter and its mark are one letter under every switch, not only the first (b4368): the words in one spelling say the text in the other,
/// with the capital of the letter, with two marks on it (in either order) and for the short i of Cyrillic.
#[test]
fn a_letter_and_its_mark_apart_are_one_letter_under_every_way_the_words_are_read() {
    // (the text, the words): the same case in both, so that the switch for capitals has nothing to refuse.
    let same_letters = [
        ("Cafe\u{301} noir", "Caf\u{e9}"),
        ("Caf\u{e9} noir", "Cafe\u{301}"),
        // A capital with its mark: `É` is one character or `E` and an acute.
        ("E\u{301}cole", "\u{c9}cole"),
        ("\u{c9}cole", "E\u{301}cole"),
        // Two marks on one letter, written in either order (Unicode puts them in the one order): the Vietnamese `ệ`.
        ("Vie\u{323}\u{302}t Nam", "Vi\u{1ec7}t Nam"),
        ("Vie\u{302}\u{323}t Nam", "Vi\u{1ec7}t Nam"),
        ("Vi\u{1ec7}t Nam", "Vie\u{323}\u{302}t Nam"),
        ("Vi\u{1ec7}t Nam", "Vie\u{302}\u{323}t Nam"),
        ("Vie\u{302}\u{323}t Nam", "Vie\u{323}\u{302}t Nam"),
        // The short i of Cyrillic, small and capital, both ways.
        ("\u{439}од", "\u{438}\u{306}од"),
        ("\u{438}\u{306}од", "\u{439}од"),
        ("\u{419}од", "\u{418}\u{306}од"),
        ("\u{418}\u{306}од", "\u{419}од"),
    ];
    for (way, options) in WAYS {
        for (text, words) in same_letters {
            let matcher = Matcher::new(words, options);
            assert!(matcher.says(text), "{way}: {text:?} says {words:?}");
            assert!(places_are_whole_letters(&matcher, text), "{way}: the places of {words:?} in {text:?} are {:?}", matcher.spans(text));
        }
    }
}

/// The switch for capitals still counts them when the letter has a mark written apart: `É` is not `é`, and neither is the letter with a capital that is not its own.
#[test]
fn a_capital_with_its_mark_apart_is_still_a_capital_where_capitals_count() {
    for (text, words) in [("E\u{301}cole", "\u{e9}cole"), ("e\u{301}cole", "\u{c9}cole"), ("\u{419}од", "\u{439}од"), ("\u{418}\u{306}од", "\u{439}од")] {
        assert!(!Matcher::new(words, CASE).says(text), "capitals count: {text:?} does not say {words:?}");
        // The other two ways make both small first, so they read the same letter.
        for options in [PLAIN, WORD] {
            assert!(Matcher::new(words, options).says(text), "{options:?}: {text:?} says {words:?}");
        }
    }
}

/// A match that would end between a letter and its mark, or begin at a mark, is none under any of the ways (b4368): `cafe` is not the first four letters of `cafe` and an acute, the base letter
/// is not the letter with its two marks, and a mark by itself is not found in the letter it is on, in either spelling.
#[test]
fn a_match_that_would_cut_a_letter_from_its_mark_is_no_match() {
    let cut = [
        ("Cafe\u{301} noir", "Cafe"),
        ("Caf\u{e9} noir", "Cafe"),
        ("cafe\u{301}", "cafe"),
        ("cafe\u{301}", "\u{301}"),
        ("caf\u{e9}", "\u{301}"),
        // Two marks on the letter: neither the bare letter nor the letter with one of them is the letter.
        ("Vie\u{323}\u{302}t Nam", "Vie"),
        ("Vie\u{323}\u{302}t Nam", "Vie\u{323}"),
        ("Vie\u{323}\u{302}t Nam", "Vie\u{302}"),
        ("Vi\u{1ec7}t Nam", "Vie"),
        // A capital with its mark is not the bare capital.
        ("E\u{301}cole", "Ecole"),
        // The short i of Cyrillic is not the plain i.
        ("\u{438}\u{306}х", "\u{438}"),
        ("\u{439}х", "\u{438}"),
    ];
    for (way, options) in WAYS {
        for (text, words) in cut {
            let matcher = Matcher::new(words, options);
            assert!(!matcher.says(text), "{way}: {text:?} says {words:?}");
            assert!(matcher.spans(text).is_empty(), "{way}: {words:?} has a place in {text:?}: {:?}", matcher.spans(text));
        }
    }
}

/// Where a letter and its mark are written apart in one place of a line and the words are in another, the place that is lit is the words, whole: the line is not lit by a place that begins or ends in the middle of a letter.
#[test]
fn a_place_in_a_line_with_a_letter_apart_is_still_the_words_and_whole_letters() {
    let text = "cafe\u{301} and a cafe";
    for (way, options) in WAYS {
        let matcher = Matcher::new("cafe", options);
        assert!(matcher.says(text), "{way}");
        assert_eq!(matcher.spans(text), vec![text.len() - 4..text.len()], "{way}: only the plain `cafe` at the end is a place");
    }
}

/// Ten thousand lines (`pairs::entries`: the table's texts, numbered, and four that are long and hostile) read for each of the queries of the time bound, under each way the words are read,
/// take no more than a few seconds of the processor: `says` and `spans` are both asked of every line, as the bars ask them.
#[test]
fn ten_thousand_entries_are_read_by_each_way_within_the_bound() {
    let entries = pairs::entries(10_000);
    for (way, options) in [("letters as typed", PLAIN), ("capitals count", CASE), ("a whole word", WORD), ("a pattern", PATTERN)] {
        pairs::within(&format!("find kit, {way}"), 30, || {
            let mut asked = 0usize;
            for query in pairs::QUERIES {
                let matcher = Matcher::new(query, options);
                for entry in &entries {
                    asked += usize::from(matcher.says(entry));
                    asked += matcher.spans(entry).len();
                }
            }
            std::hint::black_box(asked);
        });
    }
}