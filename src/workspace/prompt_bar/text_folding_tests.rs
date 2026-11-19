//! What the line over a terminal pane does with the words of other alphabets: `@` completes a file by the beginning of its name, the beginning
//! of its path or a piece of either, and the history is searched for a piece of a line. Both fold the case of every alphabet (b2727, `fold::lower`: they
//! folded ASCII only, and a capital Cyrillic letter was not the small one here), and the text and the query are put in the one form first (fix153 t3), so a letter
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

/// b2727: the bar folds the case of every alphabet and not of ASCII alone, as the `@` of a Thread does (`chat_offer`): `гл` completes `Глава.md`, and the other way round.
#[test]
fn a_capital_letter_of_another_alphabet_is_its_small_one_in_the_completion_of_files() {
    let (capital, small) = ("docs/\u{413}\u{43b}\u{430}\u{432}\u{430}.md".to_string(), "docs/\u{433}\u{43b}\u{430}\u{432}\u{430}.md".to_string());
    assert_eq!(complete_file_mentions("\u{433}\u{43b}", std::slice::from_ref(&capital), 5), std::slice::from_ref(&capital), "`гл` is the beginning of `Глава.md`");
    assert_eq!(complete_file_mentions("\u{413}\u{41b}\u{410}\u{412}\u{410}", std::slice::from_ref(&small), 5), std::slice::from_ref(&small), "`ГЛАВА` is `глава.md`");
    assert_eq!(complete_file_mentions("\u{43b}\u{430}\u{432}", std::slice::from_ref(&capital), 5), [capital], "a piece inside the name too");
    assert!(complete_file_mentions("\u{433}\u{43b}\u{44f}", std::slice::from_ref(&small), 5).is_empty(), "and a word that is not in it is not found");
}

/// b2727: the same for the history, which is searched for a piece of a line.
#[test]
fn a_capital_letter_of_another_alphabet_is_its_small_one_in_the_search_of_the_history() {
    let lines = vec!["git commit -m \u{416}\u{438}\u{440}\u{430}\u{444}".to_string(), "git status".to_string()];
    assert_eq!(search_history("\u{436}\u{438}\u{440}\u{430}\u{444}", &lines, 5), [lines[0].clone()], "`жираф` is in `Жираф`");
    assert_eq!(search_history("\u{416}\u{418}\u{420}", &lines, 5), [lines[0].clone()], "`ЖИР` is in `Жираф`");
    assert!(search_history("\u{437}\u{43c}\u{435}\u{44f}", &lines, 5).is_empty());
}

/// MENDED to the new fact (b2727): the line was that of ASCII letters alone, where a capital Cyrillic letter was not the small one.
#[test]
fn a_file_is_completed_by_the_letters_of_every_alphabet_as_the_other_searches_find_them() {
    let golden = "YYY--YYY-Y--Y--YYY--Y-YYYYYYYYYYYYY---YY-Y-YY-YYYYYYY--YY--";
    let deviations = [
        "tr_dotted_capital_for_i",
        "tr_i_for_dotted_capital",
        "flag_across_two_flags",
        "zero_width_space_in_a_word",
        "no_break_space_typed_as_space",
    ];
    pairs::run("prompt bar at-file", golden, &deviations, by_file);
}

/// MENDED to the new fact (b2727), as the completion of files is.
#[test]
fn the_history_is_searched_by_the_letters_of_every_alphabet_as_the_other_searches_find_them() {
    let golden = "YYY--YYY-Y--Y--YYY--Y-YYYYYYYYYYYYY---YY-Y-YY-YYYYYYY--YY--";
    let deviations = [
        "tr_dotted_capital_for_i",
        "tr_i_for_dotted_capital",
        "flag_across_two_flags",
        "zero_width_space_in_a_word",
        "no_break_space_typed_as_space",
    ];
    pairs::run("prompt bar history", golden, &deviations, by_history);
}

#[test]
fn a_letter_and_its_mark_apart_are_one_letter_in_the_completion_of_files_and_the_history() {
    // fix153 t3, and b2727 for the case: a letter and its mark in two parts are found in each other's form, and the one pair of spellings that has a capital letter of another
    // alphabet (`ru_yo_one_in_text_two_in_query`) is found now, for the case is every alphabet's; a mark alone is never a letter that is found.
    for pair in pairs::SPELLINGS {
        let (file, line) = (by_file(pair).found, by_history(pair).found);
        match pair.reader {
            pairs::Reader::Yes => assert!(file && line, "{}: not found (file {file}, line {line})", pair.name),
            pairs::Reader::No => assert!(!file && !line, "{}: found (file {file}, line {line})", pair.name),
            pairs::Reader::Maybe => {}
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
