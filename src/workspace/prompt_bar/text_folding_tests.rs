//! What the line over a terminal pane does with the words of other alphabets: `@` completes a file by the beginning of its name, the beginning
//! of its path or a piece of either, and the history is searched for a piece of a line. Both fold ASCII only (`to_ascii_lowercase`), so a capital
//! Cyrillic letter is not the small one here, and nothing is normalised. They mark nothing: a row is a path or a line.
//! Held against the table of `testkit::text_folding_pairs`, as the other places that look for a person's words are.
use super::*;
use crate::testkit::text_folding_pairs::{self as pairs, Outcome, Pair};

fn by_file(pair: &Pair) -> Outcome {
    let files = vec![format!("docs/{}", pair.text)];
    match complete_file_mentions(pair.query, &files, 5).first() {
        Some(_) => Outcome::found(Vec::new()),
        None => Outcome::not_found(),
    }
}

fn by_history(pair: &Pair) -> Outcome {
    let lines = vec![format!("git commit -m {}", pair.text)];
    match search_history(pair.query, &lines, 5).first() {
        Some(_) => Outcome::found(Vec::new()),
        None => Outcome::not_found(),
    }
}

#[test]
fn a_file_is_completed_by_ascii_letters_alone_so_a_capital_cyrillic_letter_is_not_the_small_one() {
    let golden = "---------Y--Y--YY--------------Y-----------YY-YYYYYYY--YY--";
    let deviations = [
        "ru_capital_for_small",
        "ru_small_for_capital",
        "ru_yo_both_cases",
        "ru_short_i_one_letter",
        "ru_short_i_two_in_text",
        "ru_short_i_two_in_query",
        "tr_dotted_capital_for_i",
        "tr_i_for_dotted_capital",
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
        "ko_jamo_query_for_syllables",
        "ko_syllable_query_for_jamo",
        "fullwidth_case",
        "dz_capital_for_titlecase",
        "roman_numeral_case",
        "circled_letter_case",
        "flag_across_two_flags",
        "zero_width_space_in_a_word",
        "no_break_space_typed_as_space",
    ];
    pairs::run("prompt bar at-file", &golden, &deviations, by_file);
}

#[test]
fn the_history_is_searched_by_ascii_letters_alone_so_a_capital_cyrillic_letter_is_not_the_small_one() {
    let golden = "---------Y--Y--YY--------------Y-----------YY-YYYYYYY--YY--";
    let deviations = [
        "ru_capital_for_small",
        "ru_small_for_capital",
        "ru_yo_both_cases",
        "ru_short_i_one_letter",
        "ru_short_i_two_in_text",
        "ru_short_i_two_in_query",
        "tr_dotted_capital_for_i",
        "tr_i_for_dotted_capital",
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
        "ko_jamo_query_for_syllables",
        "ko_syllable_query_for_jamo",
        "fullwidth_case",
        "dz_capital_for_titlecase",
        "roman_numeral_case",
        "circled_letter_case",
        "flag_across_two_flags",
        "zero_width_space_in_a_word",
        "no_break_space_typed_as_space",
    ];
    pairs::run("prompt bar history", &golden, &deviations, by_history);
}

#[test]
fn ten_thousand_files_and_lines_are_looked_through_in_a_bounded_time() {
    let files = pairs::entries(10_000);
    pairs::within("prompt bar", 10, || {
        for query in pairs::QUERIES {
            let _ = complete_file_mentions(query, &files, 20);
            let _ = search_history(query, &files, 20);
        }
    });
}
