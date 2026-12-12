//! The row `Tab status` of the Appearance page (`tab_status` and `tab_words`, which were the rows `Activity in tabs` and `Words on tabs`): one choice of what a tab says of how its agent stands, the dot, the words,
//! both or neither. A press writes both keys and nothing else of the file, the readout says what the file has, the row stands in the first card of the page, and the search finds it by the titles of the two rows
//! it joined and by what a person who wants quiet tabs would type.

use super::agent_list::found;
use super::cursor_rows::into_view;
use super::select::choose;
use super::*;
use crate::config::TabSays;

#[gpui_kit::test]
fn the_choice_is_a_select_of_four_words_a_press_picks_what_a_tab_says_and_the_file_has_both_keys_after_it(cx: &mut TestAppContext) {
    let (_guard, handle, view) = settings_window(cx, Page::Appearance, &Config::default());
    let (picked, _listening) = listen(cx, &view);
    // A window that a test opens has the dot and not the words, as a window that a script drives does.
    assert!(said(cx, &view).contains("tab status: on") && said(cx, &view).contains("tab words: off"), "{}", said(cx, &view));
    // Four words are a chip and a list under it (`controls::SELECT_FROM`); the words of the list are drawn only while it is open.
    let boxes = into_view(cx, handle, &view, "select-tab-status");
    assert!(boxes.has("select-tab-status"), "four words are a chip: {:?}", boxes.0.keys().filter(|name| name.contains("tab-status")).collect::<Vec<_>>());
    click(cx, handle, "select-tab-status");
    let list = drawn(cx, handle);
    for word in ["off", "dot", "words", "both"] {
        assert!(list.has(&format!("tab-status-{word}")), "the list has {word}: {:?}", list.0.keys().filter(|name| name.starts_with("tab-status")).collect::<Vec<_>>());
    }
    click(cx, handle, "tab-status-off");
    choose(cx, handle, "select-tab-status", "tab-status-both");
    assert_eq!(*picked.borrow(), [Pick::TabSays(TabSays::Nothing), Pick::TabSays(TabSays::Both)], "each press says only its own choice");
    // What each press writes, read back as the window reads the file: both keys, and what the file had is as it was.
    for says in [TabSays::Nothing, TabSays::Mark, TabSays::Words, TabSays::Both] {
        let written = crate::config_edit::apply("theme = \"dark\"\n", &Pick::TabSays(says).changes()).unwrap();
        let config = Config::parse(&written).unwrap();
        assert!(written.contains("theme = \"dark\""), "what the file had is as it was: {written}");
        assert_eq!((config.tab_status, config.tab_words), (says.mark(), Some(says.words())), "{written}");
    }
}

#[gpui_kit::test]
fn the_page_says_what_the_file_has_and_the_other_switches_of_the_tabs_are_not_touched(cx: &mut TestAppContext) {
    let off = Config { tab_status: false, tab_words: Some(false), ..Config::default() };
    let (_guard, _handle, view) = settings_window(cx, Page::Appearance, &off);
    assert!(said(cx, &view).contains("tab status: off") && said(cx, &view).contains("tab words: off"), "{}", said(cx, &view));
    assert!(said(cx, &view).contains("tab bounce: off"), "the other switches of the tabs are not touched: {}", said(cx, &view));
    drop(_guard);
    let words = Config { tab_status: false, tab_words: Some(true), ..Config::default() };
    let (_guard, _handle, view) = settings_window(cx, Page::Appearance, &words);
    assert!(said(cx, &view).contains("tab status: off") && said(cx, &view).contains("tab words: on"), "a file that has the words and no dot is shown as it is: {}", said(cx, &view));
}

#[gpui_kit::test]
fn the_row_stands_in_the_first_card_after_the_compact_layout_and_the_search_finds_it_by_every_title_it_joined(cx: &mut TestAppContext) {
    let (_guard, handle, view) = settings_window(cx, Page::Appearance, &Config::default());
    let items = cx.update_window(handle, |_, window, cx| view.update(cx, |view, cx| view.items(Page::Appearance, window, cx))).expect("the window is open");
    let first: Vec<&str> = items.iter().filter_map(|item| if let Item::Row(row) = item { Some(row.title) } else { None }).collect();
    assert_eq!(first[first.len() - 2..], ["Tab status", "Tab list"], "the first card ends with what a tab says and the list's own row: {first:?}");
    for query in ["tab status", "activity in tabs", "words on tabs", "working dots", "quiet tabs", "tab announce", "agent asks"] {
        let rows = found(cx, handle, &view, query);
        assert!(rows.contains(&"appearance/Tab status".to_string()), "searching for {query:?} finds the row: {rows:?}");
    }
}
