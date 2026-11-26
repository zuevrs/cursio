//! The panes of a tab that has several, as rows of the one search (`palette_panes`): they are a kind of their own (`Kind::Pane`), found by what the words mean of them as a tab is, listed under `#`
//! with the tabs, never at rest, and a row of one runs as a go to (`Choice::Pane`). Which panes get a row, and what picking one does, is the window's (`workspace/palette_panes_window_tests.rs`).

use super::*;

fn nothing_picked() -> One {
    One { sources: Sources::default(), recent: Vec::new() }
}

/// A tab named `Server` with two panes and a tab named `Notes`, as the window gives them: the tabs first, then the panes.
fn tabs_and_panes() -> Vec<Entry> {
    vec![
        Entry::tab(0, "Server", Some("api")),
        Entry::tab(1, "Notes", Some("docs")),
        Entry::pane(7, "Claude Code", Some("Server \u{b7} Refactoring the parser")),
        Entry::pane(8, "zsh", Some("Server \u{b7} ~/work/api")).knowing("deploy staging"),
    ]
}

fn group(rows: &[Row], name: &str) -> Vec<String> {
    rows.iter().filter(|row| row.group == name && !matches!(row.entry.choice, Choice::More { .. })).map(|row| row.entry.title.clone()).collect()
}

#[test]
fn a_pane_is_a_row_of_its_own_kind_that_goes_to_it_and_is_remembered_by_nothing() {
    let entry = Entry::pane(7, "Claude Code", None);
    assert_eq!(entry.choice, Choice::Pane(7));
    assert_eq!(entry.choice.kind(), Some(Kind::Pane));
    assert_eq!(entry.choice.key(), None, "a pane is a thing of now: it is not among what was picked lately");
    assert!(!entry.choice.quiet_at_rest(), "it is listed under # as a tab is");
    assert_eq!(Kind::Pane.narrow(), Narrow::Tabs, "it is in the list that # narrows to, with the tabs and the projects");
    assert!(Narrow::Tabs.wants(Kind::Pane) && !Narrow::Files.wants(Kind::Pane));
}

#[test]
fn what_the_words_mean_of_a_pane_lists_it_under_panes_and_not_under_tabs() {
    let rows = search(&tabs_and_panes(), &nothing_picked(), Narrow::All, "claude");
    assert_eq!(group(&rows, Kind::Pane.heading()), ["Claude Code"], "its name");
    assert!(group(&rows, Kind::Tab.heading()).is_empty(), "the tab holds none of the words");
    let rows = search(&tabs_and_panes(), &nothing_picked(), Narrow::All, "staging");
    assert_eq!(group(&rows, Kind::Pane.heading()), ["zsh"], "a word that only its keywords have");
    let rows = search(&tabs_and_panes(), &nothing_picked(), Narrow::All, "zzzz");
    assert!(rows.is_empty(), "words that nothing has list nothing");
}

#[test]
fn the_row_of_a_pane_stands_after_the_row_of_its_tab_when_both_match_as_well() {
    let rows = search(&tabs_and_panes(), &nothing_picked(), Narrow::All, "server");
    let kinds: Vec<Option<Kind>> = rows.iter().map(|row| row.entry.choice.kind()).collect();
    assert_eq!(kinds.first(), Some(&Some(Kind::Tab)), "the tab named for the words is the first group: {kinds:?}");
    assert!(kinds.contains(&Some(Kind::Pane)), "and its panes are listed for the tab's name in their rows: {kinds:?}");
}

#[test]
fn nothing_typed_lists_no_pane_and_a_hash_lists_them_after_the_tabs() {
    let at_rest = search(&tabs_and_panes(), &nothing_picked(), Narrow::All, "");
    assert!(at_rest.iter().all(|row| row.entry.choice.kind() != Some(Kind::Pane)), "a pane is looked for, not listed at rest");
    let narrowed = search(&tabs_and_panes(), &nothing_picked(), Narrow::Tabs, "");
    let kinds: Vec<Option<Kind>> = narrowed.iter().map(|row| row.entry.choice.kind()).collect();
    assert_eq!(kinds, [Some(Kind::Tab), Some(Kind::Tab), Some(Kind::Pane), Some(Kind::Pane)], "the tabs, then the panes, in the order the window gave them");
    let words = search(&tabs_and_panes(), &nothing_picked(), Narrow::Tabs, "pars");
    assert_eq!(words.iter().map(|row| row.entry.title.as_str()).collect::<Vec<_>>(), ["Claude Code"], "# and words find the pane by what its second line says");
}

#[test]
fn a_group_of_panes_that_is_cut_says_how_many_more_and_the_row_narrows_to_the_list_that_has_them() {
    let mut entries = vec![Entry::tab(0, "Server", None)];
    entries.extend((0..5).map(|n| Entry::pane(10 + n, &format!("api {n}"), Some("Server"))));
    let rows = search(&entries, &nothing_picked(), Narrow::All, "api");
    assert_eq!(group(&rows, Kind::Pane.heading()).len(), goto::most_rows(Kind::Pane, goto::How::Typed));
    let more = rows.iter().find(|row| matches!(row.entry.choice, Choice::More { .. })).expect("a row for the rest");
    assert_eq!(more.entry.choice, Choice::More { narrow: Narrow::Tabs, count: 2 });
    assert_eq!(more.entry.title, goto::more_title(Kind::Pane, 2));
    assert_ne!(goto::more_title(Kind::Pane, 2), goto::more_title(Kind::Tab, 2), "it counts panes, not tabs");
}
