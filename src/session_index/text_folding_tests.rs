//! What the search of words in Threads (`Words`, the Words kind of the one search, ⇧⌘S with a few words) does with the words of other alphabets.
//! It is the one search that folds on purpose: `fold` makes a letter small, takes the accents off the Latin ones and makes `ё` an `е`; a mark that
//! is apart from its letter (U+0300 to U+036F) is not looked at; a word is a run of letters and digits; a query asks for nothing unless it has a word
//! of three letters or more (or a letter of Kana or Han). Its marks are places in the letters of the excerpt it shows, held here as bytes of that line.
use super::*;
use crate::testkit::text_folding_pairs::{self as pairs, Outcome, Pair, byte_ranges};

fn in_words(pair: &Pair) -> Outcome {
    let Some(words) = Words::parse(pair.query) else { return Outcome::not_found() };
    if !words.say(pair.text) {
        return Outcome::not_found();
    }
    let (line, places) = excerpt(pair.text, &words);
    let ranges: Vec<std::ops::Range<usize>> = places.iter().map(|at| *at..*at + 1).collect();
    let marked = byte_ranges(&line, &ranges);
    Outcome::found_in(line, marked)
}

#[test]
fn the_search_of_words_in_threads_folds_on_purpose_and_marks_the_words_it_found() {
    let golden = "YYYYYY--YYYYYYYYYY--YY---YYYY-----Y-----------------Y--YYY-";
    let deviations = [
        "ru_yo_typed_for_ye",
        "ru_short_i_two_in_text",
        "ru_short_i_two_in_query",
        "tr_dotless_for_dotted_i",
        "el_final_sigma_for_capital",
        "el_capital_for_final_sigma",
        "el_medial_and_final_sigma",
        "vi_stacked_apart_in_text",
        "vi_stacked_apart_in_query",
        "ko_syllable_prefix",
        "ko_jamo_query_for_syllables",
        "ko_syllable_query_for_jamo",
        "dz_capital_for_titlecase",
        "roman_numeral_case",
        "circled_letter_case",
        "emoji_skin_whole",
        "family_whole",
        "flag_whole",
        "keycap_whole",
        "zero_width_space_in_a_word",
        "no_break_space_typed_as_space",
    ];
    let outcomes = pairs::run("words in threads", &golden, &deviations, in_words);
    for (pair, outcome) in pairs::PAIRS.iter().zip(&outcomes) {
        if !outcome.found {
            continue;
        }
        let words = Words::parse(pair.query).expect("a query that found something has words");
        let marked: String = outcome.marked_text(pair.text).chars().filter(|ch| !is_mark(*ch)).map(fold).collect();
        for word in words.list() {
            assert!(marked.contains(word), "{}: {word:?} is not in what is marked, {marked:?}", pair.name);
        }
    }
}

#[test]
fn ten_thousand_messages_are_looked_through_in_a_bounded_time() {
    let texts = pairs::entries(10_000);
    pairs::within("words in threads", 8, || {
        for query in pairs::QUERIES {
            let Some(words) = Words::parse(query) else { continue };
            let said = texts.iter().filter(|text| words.say(text)).count();
            if let Some(text) = texts.iter().find(|text| words.say(text)) {
                let (line, places) = excerpt(text, &words);
                assert!(places.iter().all(|at| *at < line.chars().count()), "{query:?}: the marks are inside the excerpt");
            }
            assert!(said <= texts.len());
        }
    });
}
