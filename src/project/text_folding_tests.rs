//! What the search of a project's files by name (`cursio project files --find`, the tool of an agent) does with the words of other alphabets. The
//! query is ONE piece of text, trimmed and not cut at blanks; it and each path are made small as a whole (`str::to_lowercase`: `İ` is `i` and a dot,
//! a sigma that ends a word is `ς`), and a path is found when its name is the query, begins with it or has it, or when the path has it. The
//! answer is a list of paths, so there are no marks to check.
use super::*;
use crate::testkit::text_folding_pairs::{self as pairs, Outcome, Pair};

fn in_a_path(pair: &Pair) -> Outcome {
    let files = [format!("docs/{}", pair.text)];
    if search(&files, pair.query).len() == 1 { Outcome::found(Vec::new()) } else { Outcome::not_found() }
}

#[test]
fn the_search_of_a_projects_files_folds_the_whole_path_and_takes_the_query_as_one_piece_of_text() {
    let golden = "YYY--Y---Y--Y--YYY--Y-YYYYYYY--Y--Y---YY-Y-YY-YYYYYYY--YY--";
    let deviations = [
        "ru_short_i_two_in_text",
        "ru_short_i_two_in_query",
        "tr_dotted_capital_for_i",
        "tr_i_for_dotted_capital",
        "vi_stacked_apart_in_text",
        "vi_stacked_apart_in_query",
        "ko_jamo_query_for_syllables",
        "ko_syllable_query_for_jamo",
        "flag_across_two_flags",
        "zero_width_space_in_a_word",
        "no_break_space_typed_as_space",
    ];
    pairs::run("project file find", golden, &deviations, in_a_path);
}

#[test]
fn a_path_in_a_wider_alphabet_ranks_after_a_shorter_one_of_as_many_letters_whatever_the_order_they_came_in() {
    // The rank is the kind of hit, then the length of the path in BYTES, then the path: a Russian name of four letters is eight bytes.
    let files: Vec<String> = vec!["src/\u{43f}\u{440}\u{438}\u{432}.rs".into(), "src/abcd.rs".into()];
    let backwards: Vec<String> = files.iter().rev().cloned().collect();
    for list in [&files, &backwards] {
        let found: Vec<&str> = search(list, ".rs").into_iter().map(String::as_str).collect();
        assert_eq!(found, ["src/abcd.rs", "src/\u{43f}\u{440}\u{438}\u{432}.rs"], "the one of fewer bytes first, from {list:?}");
    }
}

#[test]
fn ten_thousand_files_are_looked_through_in_a_bounded_time() {
    let paths: Vec<String> = pairs::entries(10_000).iter().enumerate().map(|(n, name)| format!("src/{}/{name}", n % 40)).collect();
    pairs::within("project file find", 8, || {
        for query in pairs::QUERIES {
            let found = search(&paths, query);
            assert!(found.len() <= paths.len(), "{query:?}");
        }
    });
}
