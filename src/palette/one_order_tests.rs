//! What the one search lists first (`build96_tabs_panes_keys_moves`, t8; Tern 0.9.8: "puts Recent, Open and better-matching commands first, and
//! skips panes that match only scattered letters"). The ranking is one function (`goto::rank_reaching`); the tests hold it to a table: for
//! each query, the tabs that are open and which of them are listed, in which order. A tab is open by being there, a thing picked lately is
//! first of two that match as well, a match that begins as typed is above one that runs through a word, and a tab whose letters are only strewn
//! through its words is not listed in the mixed list (a list narrowed to tabs, which the person asked for, still finds it).

use super::*;

fn open_tabs(titles: &[&str]) -> Vec<Entry> {
    titles.iter().enumerate().map(|(ix, title)| Entry::tab(ix, title, Some("api"))).collect()
}

fn nothing_picked() -> One {
    One { sources: Sources::default(), recent: Vec::new() }
}

/// The titles of the rows of one group, in the order shown, `more` rows left out.
fn group(rows: &[Row], name: &str) -> Vec<String> {
    rows.iter()
        .filter(|row| row.group == name && !matches!(row.entry.choice, Choice::More { .. }))
        .map(|row| row.entry.title.clone())
        .collect()
}

/// The query, the tabs that are open, and the tabs the mixed list shows for it, in order.
const TABLE: &[(&str, &[&str], &[&str])] = &[
    // The letters begin the words of the title: meant.
    ("bst", &["Build Server Tests", "Notes"], &["Build Server Tests"]),
    // A run of three letters is meant wherever it stands in a word.
    ("erv", &["Build Server Tests", "Notes"], &["Build Server Tests"]),
    // A word that begins as typed, and a title that begins as typed.
    ("serv", &["Build Server Tests", "Notes"], &["Build Server Tests"]),
    ("not", &["Build Server Tests", "Notes"], &["Notes"]),
    // The letters are all in the title, in order, but they begin no word and run nowhere: strewn, and the tab is not listed.
    ("bvr", &["Build Server Tests", "Notes"], &[]),
    ("bsr", &["Build Server Tests", "Notes"], &[]),
    // Of two that are meant, what begins as typed is above what only has the run inside.
    ("test", &["Contest results", "Tests"], &["Tests", "Contest results"]),
    // Of two as good, the one that comes first in the list stays first (the tabs are in the order of the strip).
    ("api", &["api one", "api two"], &["api one", "api two"]),
];

#[test]
fn the_mixed_list_shows_the_open_tabs_that_the_query_means_and_not_the_ones_it_only_strews_letters_through() {
    for (query, titles, wanted) in TABLE {
        let rows = search(&open_tabs(titles), &nothing_picked(), Narrow::All, query);
        assert_eq!(group(&rows, "Tabs"), *wanted, "the query {query:?} over the tabs {titles:?}");
    }
}

#[test]
fn a_list_narrowed_to_tabs_still_finds_a_tab_by_letters_strewn_through_it() {
    let entries = open_tabs(&["Build Server Tests", "Notes"]);
    let rows = search(&entries, &nothing_picked(), Narrow::Tabs, "bvr");
    let titles: Vec<&str> = rows.iter().map(|row| row.entry.title.as_str()).collect();
    assert_eq!(titles, ["Build Server Tests"], "the person asked for tabs, so letters that are strewn find one");
}

#[test]
fn of_two_commands_that_match_as_well_the_one_picked_lately_is_first_and_it_follows_what_was_picked() {
    let entries = vec![Entry::command(Command::SplitRight), Entry::command(Command::SplitDown)];
    let down = Entry::command(Command::SplitDown).choice.key().expect("a command has a key");
    let right = Entry::command(Command::SplitRight).choice.key().expect("a command has a key");
    let first = |recent: Vec<String>| {
        let rows = search(&entries, &One { sources: Sources::default(), recent }, Narrow::All, "split");
        group(&rows, "Commands")
    };
    assert_eq!(first(vec![down.clone()])[0], Command::SplitDown.title());
    assert_eq!(first(vec![right.clone()])[0], Command::SplitRight.title());
    // The newer of two that were both picked lately is the first of them.
    assert_eq!(first(vec![down.clone(), right.clone()])[0], Command::SplitDown.title());
    assert_eq!(first(vec![right, down])[0], Command::SplitRight.title());
}

#[test]
fn a_tab_with_a_match_in_its_folder_or_its_keywords_is_listed_though_its_title_has_none() {
    // The second line is searched as a word that the query begins: the folder `api` is the word, not letters strewn through the title.
    let entries = open_tabs(&["zzz", "yyy"]);
    let rows = search(&entries, &nothing_picked(), Narrow::All, "api");
    assert_eq!(group(&rows, "Tabs"), ["zzz", "yyy"]);
}

/// The titles of the rows that are commands, in the order the list shows them.
fn command_titles(rows: &[Row]) -> Vec<String> {
    rows.iter().filter(|row| matches!(row.entry.choice, Choice::Command(_))).map(|row| row.entry.title.clone()).collect()
}

#[test]
fn the_word_changes_lists_show_what_changed_first_and_not_a_title_that_spells_it_across_two_words() {
    // b692: `Change interface style...` has `Change` and the `s` of `style`, which spell `changes` across two words, and it stood above the
    // command whose own words say `changes`. The row has the word in its keywords already, so no word is added to it.
    let entries: Vec<Entry> = Command::ALL.iter().copied().map(Entry::command).collect();
    for narrow in [Narrow::All, Narrow::Commands] {
        let found = command_titles(&search(&entries, &nothing_picked(), narrow, "changes"));
        assert_eq!(found.first().map(String::as_str), Some("Show what changed"), "{narrow:?}: {found:?}");
    }
    // The title that only spells the word is lowered, not left out: the list of commands still has it, after the rows that have the word.
    let found = command_titles(&search(&entries, &nothing_picked(), Narrow::Commands, "changes"));
    let spread = found.iter().position(|title| title == "Change interface style\u{2026}").expect("it is still found");
    let own = found.iter().position(|title| title == "Show what changed").expect("it is found");
    assert!(own < spread, "{found:?}");
}
