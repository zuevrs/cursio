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
        untitled: false,
        pr: None,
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
    let golden = "YYY--YYY-YYYY--YYY--Y-YYYYYYYYYYYYY---YY-Y-YY-YYYYYYY--YYYY";
    let deviations = [
        "flag_across_two_flags",
        "zero_width_space_in_a_word",
    ];
    pairs::run("sessions filter", golden, &deviations, in_a_session_title);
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
fn a_name_in_two_forms_of_one_word_is_two_rows_and_a_query_in_either_form_finds_both() {
    // `й` as one character and as `и` and a breve: the two are rows of their own, as two sessions are. Mended in fix153 t3 to the new fact: the name and
    // the words typed are put in the one form first (`fold`), so each form finds both rows (it found only its own before).
    let items = vec![session("Йод", 2), session("\u{418}\u{306}од", 1)];
    assert_eq!(narrowed(&items, ""), [0, 1]);
    assert_eq!(narrowed(&items, "йод"), [0, 1]);
    assert_eq!(narrowed(&items, "\u{438}\u{306}од"), [0, 1]);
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
fn a_letter_and_its_mark_apart_are_one_letter_in_the_filters_of_the_sessions() {
    pairs::spellings("sessions filter", in_a_session_title);
}

#[test]
fn the_same_keys_on_the_other_layout_go_with_a_session_as_a_second_form_of_the_words() {
    // `ыкс` is the keys of `src`, and `ghbdtn` those of `привет`: a person who forgot which layout was on finds the session that was meant.
    let items = vec![session("Fix the loader", 3), session("Привет мир", 2), session("Src notes", 1)];
    assert_eq!(narrowed(&items, "ыкс"), [2]);
    assert_eq!(narrowed(&items, "ЫКС"), [2], "a capital is the same keys");
    assert_eq!(narrowed(&items, "ghbdtn"), [1]);
    assert_eq!(narrowed(&items, "src"), [2], "the words as typed go with it as they always did");
    // Both forms keep a row: what was typed is looked for as it is and as the other layout reads it.
    let both = vec![session("ыкс notes", 2), session("src notes", 1)];
    assert_eq!(narrowed(&both, "ыкс"), [0, 1]);
    // A query that has the letters of both layouts, digits alone and a blank one have no second form: the first two are looked for as typed, and nothing typed is every row.
    assert_eq!(narrowed(&both, "ыкс notes"), [0]);
    assert!(narrowed(&items, "123").is_empty());
    assert_eq!(narrowed(&items, "   "), [0, 1, 2]);
}
