//! What the filter of the Sessions panel does with the words of other alphabets. Each word of what was typed must be in the text of a session
//! (the name the person gave it, the title, the folder, the agent, the note), and both are made small as a whole (`str::to_lowercase`: `İ` is `i`
//! and a dot, a sigma that ends a word is `ς`); the words are cut at white space, and a text is found as text: no letters in order, no accent
//! taken off. The order of the rows is by the time of the session, newest first, and sessions of one time keep the order they came in.
use super::*;
use crate::testkit::text_folding_pairs::{self as pairs, Outcome, Pair};

fn session(title: &str, at: u64) -> Item {
    Item {
        key: format!("claude:{at}"),
        agent: "x".into(),
        title: title.into(),
        cwd: PathBuf::from("/p"),
        at: Some(SystemTime::UNIX_EPOCH + Duration::from_secs(at)),
    }
}

fn narrowed(items: &[Item], words: &str) -> Vec<usize> {
    let filter = Filter { text: words.into(), ..Filter::default() };
    let arranged = arrange(items, &Marks::default(), &filter, None);
    arranged.pinned.iter().chain(&arranged.rest).copied().collect()
}

fn in_a_session_title(pair: &Pair) -> Outcome {
    if narrowed(&[session(pair.text, 1)], pair.query) == [0] { Outcome::found(Vec::new()) } else { Outcome::not_found() }
}

#[test]
fn the_filter_of_the_sessions_folds_the_whole_text_and_finds_it_as_text() {
    let golden = "YYY--Y---Y--Y--YYY--Y-YYYYYYY--Y--Y---YY-Y-YY-YYYYYYY--YYYY";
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
    ];
    pairs::run("sessions filter", golden, &deviations, in_a_session_title);
}

/// The list of the agents at work passes the same filter by what its row says and the name of the agent (`family_rows::running_passes`).
fn among_the_running(pair: &Pair) -> Outcome {
    let filter = Filter { text: pair.query.into(), ..Filter::default() };
    if super::super::family_rows::running_passes(&filter, "Codex", &[pair.text]) { Outcome::found(Vec::new()) } else { Outcome::not_found() }
}

#[test]
fn the_running_list_passes_the_filter_by_the_whole_text_of_its_row_as_the_sessions_do() {
    let golden = "YYY--Y---Y--Y--YYY--Y-YYYYYYY--Y--Y---YY-Y-YY-YYYYYYY--YYYY";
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
    ];
    pairs::run("running filter", golden, &deviations, among_the_running);
}

#[test]
fn the_order_of_the_rows_is_the_time_and_then_the_order_they_came_in_whatever_the_names() {
    let titles = ["Яблоко", "apple", "Ёлка", "елка", "Éclair", "éclair", "Z", "я"];
    let items: Vec<Item> = titles.iter().enumerate().map(|(n, title)| session(title, [5, 5, 9, 9, 1, 1, 7, 7][n])).collect();
    let order = narrowed(&items, "");
    assert_eq!(order, [2, 3, 6, 7, 0, 1, 4, 5], "newest first, and one time keeps the order it came in");
    for shuffle in 0..4 {
        let mut again: Vec<usize> = (0..items.len()).collect();
        again.rotate_left(shuffle);
        let reordered: Vec<Item> = again.iter().map(|at| items[*at].clone()).collect();
        let titles_in_order: Vec<&str> = narrowed(&reordered, "").iter().map(|at| reordered[*at].title.as_str()).collect();
        let times: Vec<u64> = narrowed(&reordered, "").iter().map(|at| reordered[*at].at.unwrap().duration_since(SystemTime::UNIX_EPOCH).unwrap().as_secs()).collect();
        assert!(times.windows(2).all(|two| two[0] >= two[1]), "{titles_in_order:?}");
    }
}

#[test]
fn a_name_in_two_forms_of_one_word_is_two_rows_and_a_query_in_one_form_finds_the_one() {
    // `й` as one character and as `и` and a breve: the two are rows of their own, as two sessions are, and each is found by its own form only.
    let items = vec![session("Йод", 2), session("\u{418}\u{306}од", 1)];
    assert_eq!(narrowed(&items, ""), [0, 1]);
    assert_eq!(narrowed(&items, "йод"), [0]);
    assert_eq!(narrowed(&items, "\u{438}\u{306}од"), [1]);
}

#[test]
fn ten_thousand_sessions_are_looked_through_in_a_bounded_time() {
    let items: Vec<Item> = pairs::entries(10_000).iter().enumerate().map(|(n, title)| session(title, n as u64)).collect();
    pairs::within("sessions filter", 8, || {
        for query in pairs::QUERIES {
            let found = narrowed(&items, query);
            assert!(found.len() <= items.len(), "{query:?}");
        }
    });
}

#[test]
fn ten_thousand_running_rows_are_looked_through_in_a_bounded_time() {
    let said = pairs::entries(10_000);
    pairs::within("running filter", 8, || {
        for query in pairs::QUERIES {
            let filter = Filter { text: query.to_string(), ..Filter::default() };
            let kept = said.iter().filter(|row| super::super::family_rows::running_passes(&filter, "Codex", &[row.as_str()])).count();
            assert!(kept <= said.len(), "{query:?}");
        }
    });
}
