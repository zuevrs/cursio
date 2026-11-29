//! The list of tabs put in order by their titles (`list_sort = "title"`) and the projects by their names, held against names that a Russian, a Turkish and a German
//! reader writes. The key is `fold::order_key`: the name made small as a whole (`str::to_lowercase`) and in one composed form (`й` written as one letter or as `и` and a breve is one
//! letter), compared by code point, with `ё` read as `е` for the first comparison and standing right after it where the rest is the same, as a Russian dictionary has it (his
//! A1152g, «Да, как в словаре»; before it `ё` stood after `я`, and the two spellings of `й` were two keys). What a Turkish or a German reader writes is pinned as it was and was
//! not part of that order: `İ` (an `i` and a dot) stands after every plain `i`, and the capital sharp s is the small one.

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

/// The heads of the projects, each project named as one of `names` and holding one tab, in the order that the list under `title` puts them.
fn heads_in_order(names: &[&str]) -> Vec<String> {
    let rows: Vec<Row> = names.iter().enumerate().map(|(n, name)| tab(n as u64, &format!("t{n}"), Some(format!("/work/{name}").as_str()))).collect();
    let places = places_by(&rows, ListSort::Title);
    sorted(sections(&rows, false, &[]), ListSort::Title, |at| places[at])[0].groups.iter().map(|group| group.name.clone()).collect()
}

#[test]
fn the_title_sort_puts_yo_beside_ye_and_keeps_names_that_differ_only_in_case_in_the_order_of_the_tabs() {
    // MENDED to his decision (A1152g, «Да, как в словаре»): this pinned `ё` after every word of the alphabet, with the `я`. A reader of Russian looks for `ёж` beside `еж`.
    // Яблоко, арбуз, Банан, ёж, еж, Еж, ёлка: `еж` and `Еж` are one key and stand in the order of their tabs, `ёж` right after them and before `ёлка`, which is `елка` for the first look.
    let titles = ["\u{42f}\u{431}\u{43b}\u{43e}\u{43a}\u{43e}", "\u{430}\u{440}\u{431}\u{443}\u{437}", "\u{411}\u{430}\u{43d}\u{430}\u{43d}", "\u{451}\u{436}", "\u{435}\u{436}", "\u{415}\u{436}", "\u{451}\u{43b}\u{43a}\u{430}"];
    let want = ["\u{430}\u{440}\u{431}\u{443}\u{437}", "\u{411}\u{430}\u{43d}\u{430}\u{43d}", "\u{435}\u{436}", "\u{415}\u{436}", "\u{451}\u{436}", "\u{451}\u{43b}\u{43a}\u{430}", "\u{42f}\u{431}\u{43b}\u{43e}\u{43a}\u{43e}"];
    assert_eq!(in_order(&titles), want);
    println!("FOLDING sidebar title | yo | {:?}", in_order(&titles));
}

#[test]
fn the_title_sort_reads_the_two_spellings_of_y_breve_as_one_letter_and_puts_them_in_the_order_of_the_tabs() {
    // MENDED to his decision (A1152g): this pinned `й` as `и` and a breve (what a Mac gives a name) as a different key that stood between `и` and `й`. They are one letter now:
    // the same key, so the tab that comes first stands first, whichever way its `й` is written; both stand after `и` and before `к`.
    let titles = ["\u{43a}", "\u{439}", "\u{438}\u{306}", "\u{438}"];
    assert_eq!(in_order(&titles), ["\u{438}", "\u{439}", "\u{438}\u{306}", "\u{43a}"]);
    let titles = ["\u{43a}", "\u{438}\u{306}", "\u{439}", "\u{438}"];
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
fn the_projects_stand_by_their_small_names_with_yo_beside_ye() {
    // MENDED to his decision (A1152g): `Ёж` stood last, after `Яр`; it stands where `еж` would, between `ан` and `Яр`.
    assert_eq!(heads_in_order(&["\u{42f}\u{440}", "\u{401}\u{436}", "\u{430}\u{43d}"]), ["\u{430}\u{43d}", "\u{401}\u{436}", "\u{42f}\u{440}"]);
}

#[test]
fn a_set_of_titles_with_yo_stands_as_a_dictionary_has_it_in_mixed_case_with_a_latin_title_before_them() {
    // еж, ёж, then ела, ёлка; ее, её, ёе, ёё (the first difference is the one that decides, and `е` comes before `ё`); a Latin title stands before the Cyrillic ones, as it did.
    // ёлка, Zebra, Ела, Ёж, ЕЖ, ёё, её, ее, ёе, яма, арбуз
    let titles = [
        "\u{451}\u{43b}\u{43a}\u{430}", "Zebra", "\u{415}\u{43b}\u{430}", "\u{401}\u{436}", "\u{415}\u{416}", "\u{451}\u{451}", "\u{435}\u{451}", "\u{435}\u{435}", "\u{451}\u{435}", "\u{44f}\u{43c}\u{430}",
        "\u{430}\u{440}\u{431}\u{443}\u{437}",
    ];
    // Zebra, арбуз, ее, её, ёе, ёё, ЕЖ, Ёж, Ела, ёлка, яма
    let want = [
        "Zebra", "\u{430}\u{440}\u{431}\u{443}\u{437}", "\u{435}\u{435}", "\u{435}\u{451}", "\u{451}\u{435}", "\u{451}\u{451}", "\u{415}\u{416}", "\u{401}\u{436}", "\u{415}\u{43b}\u{430}", "\u{451}\u{43b}\u{43a}\u{430}",
        "\u{44f}\u{43c}\u{430}",
    ];
    assert_eq!(in_order(&titles), want);
    // The same set the other way round: no two of these titles have one key, so the order does not depend on the order of the tabs.
    let mut reversed = titles;
    reversed.reverse();
    assert_eq!(in_order(&reversed), want);
    // The projects are put in order by the same key.
    assert_eq!(heads_in_order(&titles), want);
}

#[test]
fn yo_written_as_ye_and_a_diaeresis_is_the_same_letter_as_yo_in_one_piece() {
    // еж, ёж, ела, ё as `е` and U+0308 followed by `лка`: the decomposed `ёлка` stands where the composed one would, after `ела`.
    let titles = ["\u{435}\u{308}\u{43b}\u{43a}\u{430}", "\u{435}\u{43b}\u{430}", "\u{451}\u{436}", "\u{435}\u{436}"];
    assert_eq!(in_order(&titles), ["\u{435}\u{436}", "\u{451}\u{436}", "\u{435}\u{43b}\u{430}", "\u{435}\u{308}\u{43b}\u{43a}\u{430}"]);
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
