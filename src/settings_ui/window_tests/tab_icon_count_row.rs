//! The row `Tab icon count` of the Appearance page (b3483, key `tab_icon_count`): a number between two arrows, `3` as a tab has always shown, from one to five. A press on an arrow picks the next number and writes nothing else,
//! an arrow stops at the end of the numbers, the line for a script says the number the file has, the row stands in the card of the icons after the others, and the search finds it.

use super::keyboard_page::touch;
use super::*;
use crate::config::TabIconCount;

#[gpui_kit::test]
fn a_press_on_an_arrow_picks_the_next_number_and_writes_nothing_else(cx: &mut TestAppContext) {
    let (_guard, handle, view) = settings_window(cx, Page::Appearance, &Config::default());
    let boxes = drawn(cx, handle);
    for name in ["tab-icon-count-down", "tab-icon-count-up", "settings-row-tab-icon-count"] {
        assert!(boxes.has(name), "{name} is on the Appearance page; what is: {:?}", boxes.0.keys().filter(|name| name.contains("count")).collect::<Vec<_>>());
    }
    let (picked, _listening) = listen(cx, &view);
    touch(cx, handle, &view, "tab-icon-count-up");
    touch(cx, handle, &view, "tab-icon-count-down");
    assert_eq!(*picked.borrow(), [Pick::TabIconCount(4), Pick::TabIconCount(2)], "an arrow picks the number it goes to and nothing else");
    // What the file says after a press, read back as the window reads it.
    let written = crate::config_edit::apply("theme = \"dark\"\n", &Pick::TabIconCount(4).changes()).unwrap();
    assert!(written.contains("theme = \"dark\""), "what the file had is as it was: {written}");
    assert_eq!(Config::parse(&written).unwrap().tab_icon_count, TabIconCount(4), "{written}");
}

#[gpui_kit::test]
fn an_arrow_at_the_end_of_the_numbers_picks_nothing_and_the_other_one_goes_back(cx: &mut TestAppContext) {
    for (end, back) in [(TabIconCount::MOST, TabIconCount::MOST - 1), (TabIconCount::LEAST, TabIconCount::LEAST + 1)] {
        let (_guard, handle, view) = settings_window(cx, Page::Appearance, &Config { tab_icon_count: TabIconCount(end), ..Config::default() });
        let (picked, _listening) = listen(cx, &view);
        touch(cx, handle, &view, "tab-icon-count-up");
        touch(cx, handle, &view, "tab-icon-count-down");
        assert_eq!(*picked.borrow(), [Pick::TabIconCount(back)], "at {end} only the arrow that goes back picks");
    }
}

#[gpui_kit::test]
fn the_line_for_a_script_says_the_number_the_file_has(cx: &mut TestAppContext) {
    for cards in [3, 1, 5] {
        let (_guard, _handle, view) = settings_window(cx, Page::Appearance, &Config { tab_icon_count: TabIconCount(cards), ..Config::default() });
        assert!(said(cx, &view).contains(&format!("tab icon count: {cards}\n")), "{cards}: {}", said(cx, &view));
        assert!(said(cx, &view).contains("tab bounce: off\n"), "the other lines of the tabs are as they were: {}", said(cx, &view));
    }
}

#[gpui_kit::test]
fn the_row_stands_in_the_card_of_the_icons_after_the_others_and_says_what_it_counts(cx: &mut TestAppContext) {
    let (_guard, handle, view) = settings_window(cx, Page::Appearance, &Config::default());
    let rows = cx
        .update_window(handle, |_, window, cx| {
            view.update(cx, |view, cx| {
                flat_items(view.items(Page::Appearance, window, cx))
                    .iter()
                    .filter_map(|item| if let Item::Row(row) = item { Some((row.title, row.detail.as_ref().map(|(words, _)| words.to_string()))) } else { None })
                    .collect::<Vec<_>>()
            })
        })
        .expect("the window is open");
    let at = |title: &str| rows.iter().position(|(row, _)| *row == title).unwrap_or_else(|| panic!("{title} is a row of the page: {:?}", rows.iter().map(|(row, _)| *row).collect::<Vec<_>>()));
    assert!(at("Tab icon count") > at("File icons"), "the rows of the icons that were there keep their order, and the new row is after them");
    assert!(at("Tab icon count") < at("Tab details"), "and it is in the card of the icons, before the card of the list");
    let detail = rows[at("Tab icon count")].1.clone().expect("the row says what it does").to_lowercase();
    assert!(detail.contains("icon") && detail.contains("tab"), "it says that it counts the icons of a tab: {detail}");
    assert!(!detail.ends_with('.'), "the page's sentences have no full stop: {detail}");
    assert!(detail.chars().count() <= 72, "a sentence that does not wrap in the page: {detail}");
}

#[gpui_kit::test]
fn a_search_for_the_count_finds_the_row_on_the_appearance_page(cx: &mut TestAppContext) {
    let (_guard, handle, view) = settings_window(cx, Page::Terminal, &Config::default());
    for query in ["tab icon count", "how many icons", "stack", "panes in a tab", "pile"] {
        cx.update_window(handle, |_, window, cx| {
            view.update(cx, |view, cx| {
                // The field keeps what was typed before: each query is typed into an empty one.
                view.search.update(cx, |field, cx| field.clear(window, cx));
                view.type_search(query, window, cx);
            })
        })
        .expect("the window is open");
        drawn(cx, handle);
        let found = cx.update(|cx| view.read(cx).results_shown.clone());
        assert!(found.iter().any(|(page, title, ..)| *page == Page::Appearance && *title == "Tab icon count"), "{query:?}: {found:?}");
    }
}
