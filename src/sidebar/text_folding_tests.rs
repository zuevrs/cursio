//! The list of tabs put in order by their titles (`list_sort = "title"`) and the projects by their names, held against names that a Russian, a Turkish and a German
//! reader writes. Pinned as it is today (no order is changed by this audit; each order below that a reader would not expect is a question for him in the report): the
//! title is made small as a whole (`str::to_lowercase`) and the keys are compared by code point, so `ё` (U+0451) stands after `я` (U+044F), `й` written as `и` and a
//! breve stands between `и` and `й`, `İ` (an `i` and a dot) stands after every plain `i`, and the capital sharp s is the small one.

use super::idle_tests::row as shell;
use super::*;
use crate::config::ListSort;
use crate::testkit::text_folding_pairs as pairs;

/// A tab with a title and, when one is given, the project it is under.
fn tab(tab: u64, title: &str, project: Option<&str>) -> Row {
    Row { title: title.to_string(), project: project.map(PathBuf::from), ..shell(tab, None, Idle::Nothing) }
}

/// The titles in the order that the sort puts them, from the top of the list to its foot (none has a project, so they are one group).
fn in_order(titles: &[&str]) -> Vec<String> {
    let rows: Vec<Row> = titles.iter().enumerate().map(|(n, title)| tab(n as u64, title, None)).collect();
    let places = places_by(&rows, ListSort::Title);
    let mut order: Vec<usize> = (0..rows.len()).collect();
    order.sort_by_key(|&at| places[at]);
    order.into_iter().map(|at| rows[at].title.clone()).collect()
}

#[test]
fn the_title_sort_puts_yo_after_ya_and_keeps_names_that_differ_only_in_case_in_the_order_of_the_tabs() {
    // Pinned as it is today: a reader of Russian looks for `ёж` beside `еж`, and the list puts it after every word of the alphabet, with the `я`.
    let titles = ["\u{42f}\u{431}\u{43b}\u{43e}\u{43a}\u{43e}", "\u{430}\u{440}\u{431}\u{443}\u{437}", "\u{411}\u{430}\u{43d}\u{430}\u{43d}", "\u{451}\u{436}", "\u{435}\u{436}", "\u{415}\u{436}", "\u{451}\u{43b}\u{43a}\u{430}"];
    let want = ["\u{430}\u{440}\u{431}\u{443}\u{437}", "\u{411}\u{430}\u{43d}\u{430}\u{43d}", "\u{435}\u{436}", "\u{415}\u{436}", "\u{42f}\u{431}\u{43b}\u{43e}\u{43a}\u{43e}", "\u{451}\u{436}", "\u{451}\u{43b}\u{43a}\u{430}"];
    assert_eq!(in_order(&titles), want);
    println!("FOLDING sidebar title | yo | {:?}", in_order(&titles));
}

#[test]
fn the_title_sort_tells_the_two_spellings_of_y_breve_apart_and_puts_the_decomposed_one_before_the_composed_one() {
    // Pinned as it is today (the report asks): `й` as `и` and a breve (what a Mac gives a name) is a different key from `й` as one letter, and sorts between `и` and `й`.
    let titles = ["\u{43a}", "\u{439}", "\u{438}\u{306}", "\u{438}"];
    assert_eq!(in_order(&titles), ["\u{438}", "\u{438}\u{306}", "\u{439}", "\u{43a}"]);
}

#[test]
fn the_title_sort_puts_dotted_capital_i_after_every_plain_i_and_the_capital_sharp_s_with_the_small_one() {
    // `İ` is made small as an `i` and a dot above, which comes after the letters that follow `i` in a word (`z`), so `İzmir` is after `Izmir` and also after `istanbul`.
    let titles = ["Istanbul", "\u{130}stanbul", "istanbul", "\u{130}zmir", "Izmir"];
    assert_eq!(in_order(&titles), ["Istanbul", "istanbul", "Izmir", "\u{130}stanbul", "\u{130}zmir"]);
    // The capital sharp s is made small as `ß`: one key with it, a different key from `ss`.
    let titles = ["strasse", "Stra\u{df}e", "STRASSE", "\u{1e9e}"];
    assert_eq!(in_order(&titles), ["strasse", "STRASSE", "Stra\u{df}e", "\u{1e9e}"]);
}

#[test]
fn the_projects_stand_by_their_small_names_with_yo_after_ya() {
    let rows = [tab(0, "t0", Some("/work/\u{42f}\u{440}")), tab(1, "t1", Some("/work/\u{401}\u{436}")), tab(2, "t2", Some("/work/\u{430}\u{43d}"))];
    let places = places_by(&rows, ListSort::Title);
    let heads: Vec<String> = sorted(sections(&rows, false, &[]), ListSort::Title, |at| places[at])[0].groups.iter().map(|group| group.name.clone()).collect();
    assert_eq!(heads, ["\u{430}\u{43d}", "\u{42f}\u{440}", "\u{401}\u{436}"]);
}

#[test]
fn ten_thousand_titles_are_put_in_order_within_the_bound() {
    let titles = pairs::entries(10_000);
    let rows: Vec<Row> = titles.iter().enumerate().map(|(n, title)| tab(n as u64, title, None)).collect();
    pairs::within("sidebar title sort", 5, || {
        let places = places_by(&rows, ListSort::Title);
        assert_eq!(places.len(), rows.len());
        let mut seen: Vec<u32> = places.clone();
        seen.sort_unstable();
        seen.dedup();
        assert_eq!(seen.len(), rows.len(), "each row has a place of its own");
    });
}
