//! What the line over a terminal pane does with the words of other alphabets: `@` completes a file by the beginning of its name, the beginning
//! of its path or a piece of either, and the history is searched for a piece of a line. Both fold the case of ASCII only (`to_ascii_lowercase`), so a
//! capital Cyrillic letter is not the small one here; but the text and the query are put in the one form first (fix153 t3, `fold::form`), so a letter
//! and its mark apart from it are the one letter that they are, as a name that macOS wrote has them. They mark nothing: a row is a path or a line.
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
    let golden = "---------Y--Y--YY------------YYYYY---------YY-YYYYYYY--YY--";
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
        "fullwidth_case",
        "dz_capital_for_titlecase",
        "roman_numeral_case",
        "circled_letter_case",
        "flag_across_two_flags",
        "zero_width_space_in_a_word",
        "no_break_space_typed_as_space",
    ];
    pairs::run("prompt bar at-file", golden, &deviations, by_file);
}

#[test]
fn the_history_is_searched_by_ascii_letters_alone_so_a_capital_cyrillic_letter_is_not_the_small_one() {
    let golden = "---------Y--Y--YY------------YYYYY---------YY-YYYYYYY--YY--";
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
        "fullwidth_case",
        "dz_capital_for_titlecase",
        "roman_numeral_case",
        "circled_letter_case",
        "flag_across_two_flags",
        "zero_width_space_in_a_word",
        "no_break_space_typed_as_space",
    ];
    pairs::run("prompt bar history", golden, &deviations, by_history);
}

#[test]
fn a_letter_and_its_mark_apart_are_one_letter_in_the_completion_of_files_and_the_history() {
    // fix153 t3. The case stays ASCII only, so the one pair of spellings that has a capital letter of another alphabet (`ru_yo_one_in_text_two_in_query`) is
    // still not found here, for its capital and not for its mark; the others are found, and a mark alone is never a letter that is found.
    for pair in pairs::SPELLINGS {
        let (file, line) = (by_file(pair).found, by_history(pair).found);
        match (pair.name, pair.reader) {
            ("ru_yo_one_in_text_two_in_query", _) => assert!(!file && !line, "{}: the capital is still not the small letter", pair.name),
            (_, pairs::Reader::Yes) => assert!(file && line, "{}: not found (file {file}, line {line})", pair.name),
            (_, pairs::Reader::No) => assert!(!file && !line, "{}: found (file {file}, line {line})", pair.name),
            (_, pairs::Reader::Maybe) => {}
        }
    }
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
