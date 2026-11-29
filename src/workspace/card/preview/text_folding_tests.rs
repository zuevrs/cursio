//! What the find of a file does with the table of pairs (the audit `night_text_folding_and_unicode_search`): a line is found where the words are said in it, whichever way a letter is written,
//! and every place is a stretch of the line on the edges of its letters. No window.

use super::find::look;
use super::lines::Row;
use crate::find_kit::Options;
use crate::testkit::text_folding_pairs::{self as pairs, Outcome, Pair};

const CASE: Options = Options { case: true, word: false, regex: false };
const WORD: Options = Options { case: false, word: true, regex: false };

fn line(text: &str) -> Row {
    Row { text: text.to_string().into(), parts: Vec::new() }
}

/// What the find of a file finds of a pair: the line is found when it has a place, and the marks are the places.
fn found(options: Options, pair: &Pair) -> Outcome {
    let found = look(&[line(pair.text)], pair.query, options);
    if found.hits.is_empty() { Outcome::not_found() } else { Outcome::found(found.hits.iter().map(|hit| hit.bytes.clone()).collect()) }
}

#[test]
fn the_pairs_are_found_in_a_file_as_they_were_with_the_letters_as_typed() {
    let golden = "YYY--YYY-YYYY--YYY--Y-YYYYYYYYYYYYY---YY-Y-YY-YYYYYYY--YY--";
    let deviations = [
        "flag_across_two_flags",
        "zero_width_space_in_a_word",
        "no_break_space_typed_as_space",
    ];
    pairs::run("file find, letters as typed", golden, &deviations, |pair| found(Options::default(), pair));
}

/// MENDED (b4368): a letter written as a letter and its mark apart is the one letter here as under the first switch, so the two Korean pairs (a syllable and its three jamo) are found now.
#[test]
fn the_pairs_are_found_in_a_file_as_they_were_where_capitals_count() {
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
    pairs::run("file find, capitals count", golden, &deviations, |pair| found(CASE, pair));
}

/// MENDED (b4368): a letter written as a letter and its mark apart is the one letter here as under the first switch, so the short i with its breve (both ways), the Vietnamese letter with its two marks
/// apart (both ways) and a Korean word written in jamo are found now. A syllable that is only the first of a longer word is still no whole word.
#[test]
fn the_pairs_are_found_in_a_file_as_they_were_where_the_words_stand_by_themselves() {
    let golden = "YYY--YYY-YYYY--YYY--Y-YYYYYYYYY--YY---YY-Y-YY-YYYYYYY--YY--";
    let deviations = [
        "ko_syllable_prefix",
        "ko_jamo_query_for_syllables",
        "flag_across_two_flags",
        "zero_width_space_in_a_word",
        "no_break_space_typed_as_space",
    ];
    pairs::run("file find, a whole word", golden, &deviations, |pair| found(WORD, pair));
}

/// A letter that is a letter and its mark apart in the file and one character in the words (what a Mac gives a file name, and a keyboard does not), or the other way round, is the same letter:
/// the line is found, and a line that has no place of its own for it is lit whole.
#[test]
fn a_line_that_has_the_words_with_a_letter_written_the_other_way_is_found_and_lit_whole() {
    for (text, query) in [("Cafe\u{301} noir", "caf\u{e9}"), ("Caf\u{e9} noir", "cafe\u{301}")] {
        let found = look(&[line(text)], query, Options::default());
        assert_eq!(found.hits.len(), 1, "{text:?} says {query:?}");
        let place = &found.hits[0].bytes;
        assert!(text.is_char_boundary(place.start) && text.is_char_boundary(place.end) && place.start < place.end, "{place:?} in {text:?}");
    }
}

/// Under the two other switches (capitals count, a whole word) a letter written the other way is the same letter too, as it is under the first (b4368): the line is found, and it is lit whole where it
/// has no place of its own. This was pinned the other way (`the_other_two_switches_do_not_find_a_letter_written_the_other_way`) and is mended to the new fact.
#[test]
fn the_other_two_switches_find_a_letter_written_the_other_way_as_the_first_does() {
    for options in [CASE, WORD] {
        for (text, query) in [("cafe\u{301} noir", "caf\u{e9}"), ("caf\u{e9} noir", "cafe\u{301}")] {
            let found = look(&[line(text)], query, options);
            assert_eq!(found.hits.len(), 1, "{text:?} says {query:?} under {options:?}");
            let place = &found.hits[0].bytes;
            assert!(text.is_char_boundary(place.start) && text.is_char_boundary(place.end) && place.start < place.end, "{place:?} in {text:?}");
        }
    }
}

/// Under every way a place never begins or ends between a letter and its mark (b4368): `cafe` is not found in `cafe` and an acute written apart, a mark by itself is not found in the letter it is on,
/// and where the same line has the letter whole elsewhere the place is that one.
#[test]
fn a_place_in_a_file_never_cuts_a_letter_from_its_mark() {
    for options in [Options::default(), CASE, WORD] {
        for (text, query) in [("cafe\u{301} noir", "cafe"), ("caf\u{e9} noir", "cafe"), ("cafe\u{301} noir", "\u{301}"), ("Vie\u{323}\u{302}t Nam", "Vie")] {
            let found = look(&[line(text)], query, options);
            assert!(found.hits.is_empty(), "{text:?} says {query:?} under {options:?}: {:?}", found.hits);
        }
        let text = "cafe\u{301} and cafe";
        let found = look(&[line(text)], "cafe", options);
        assert_eq!(found.hits.len(), 1, "{options:?}: {:?}", found.hits);
        assert_eq!(found.hits[0].bytes, text.len() - 4..text.len(), "{options:?}: the plain `cafe` at the end is the place");
    }
}

/// A sigma that ends a word, in a file that has the capitals of it.
#[test]
fn a_file_that_has_the_capitals_of_a_greek_word_is_found_by_the_word() {
    let found = look(&[line("\u{39f}\u{394}\u{39f}\u{3a3} \u{3b5}\u{3bb}\u{3bb}\u{3ac}\u{3b4}\u{3b1}")], "\u{3bf}\u{3b4}\u{3bf}\u{3c2}", Options::default());
    assert_eq!(found.hits.len(), 1);
    assert_eq!(found.hits[0].bytes, 0..8);
}

/// Ten thousand lines of a file (`pairs::entries`) read for each query of the time bound, under each way the words are read, take no more than a few seconds of the processor.
#[test]
fn ten_thousand_lines_are_found_within_the_bound() {
    let rows: Vec<Row> = pairs::entries(10_000).iter().map(|text| line(text)).collect();
    for (way, options) in [("letters as typed", Options::default()), ("capitals count", CASE), ("a whole word", WORD)] {
        pairs::within(&format!("file find, {way}"), 30, || {
            let mut hits = 0usize;
            for query in pairs::QUERIES {
                hits += look(&rows, query, options).hits.len();
            }
            std::hint::black_box(hits);
        });
    }
}