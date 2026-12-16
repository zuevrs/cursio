//! Settings, Appearance: the row `Sidebar text size`, the last of the card `Tab list`: a step down, a step up and the number between them, `System` while the file says no size. A press on an
//! arrow picks the size one point away; stepping back onto the system's own size picks none, so the key goes out of the file; an arrow stops at the end of the range; and the search
//! finds the row. What the size does to the rows of the list is in `workspace::sidebar::text_tests`.

use super::keyboard_page::touch;
use super::*;

#[gpui_kit::test]
fn a_press_on_an_arrow_picks_the_size_one_point_away_from_the_systems(cx: &mut TestAppContext) {
    let (_guard, handle, view) = settings_window(cx, Page::Appearance, &Config::default());
    let boxes = drawn(cx, handle);
    for name in ["sidebar-text-size-down", "sidebar-text-size-up", "settings-row-sidebar-text-size"] {
        assert!(boxes.has(name), "{name} is on the Appearance page; what is: {:?}", boxes.0.keys().filter(|name| name.contains("sidebar")).collect::<Vec<_>>());
    }
    let (picked, _listening) = listen(cx, &view);
    touch(cx, handle, &view, "sidebar-text-size-up");
    touch(cx, handle, &view, "sidebar-text-size-down");
    // A window of a test has a medium system: the size that a title has always had, 13 points, is where the stepper begins.
    assert_eq!(*picked.borrow(), [Pick::SidebarTextSize(Some(14)), Pick::SidebarTextSize(Some(12))], "an arrow picks the size it goes to and nothing else");
}

#[gpui_kit::test]
fn stepping_back_onto_the_systems_size_picks_none_and_the_file_loses_its_key(cx: &mut TestAppContext) {
    let (_guard, handle, view) = settings_window(cx, Page::Appearance, &Config { sidebar_text_size: Some(14), ..Config::default() });
    let (picked, _listening) = listen(cx, &view);
    touch(cx, handle, &view, "sidebar-text-size-down");
    assert_eq!(*picked.borrow(), [Pick::SidebarTextSize(None)], "13 is the system's own size here, and the system's size is no number");
    let written = crate::config_edit::apply("sidebar_text_size = 14\nui_scale = 110\n", &Pick::SidebarTextSize(None).changes()).unwrap();
    assert!(!written.contains("sidebar_text_size"), "{written}");
    assert!(written.contains("ui_scale = 110"), "what the file had besides is as it was: {written}");
}

#[gpui_kit::test]
fn an_arrow_at_the_end_of_the_range_picks_nothing_and_the_other_one_goes_back(cx: &mut TestAppContext) {
    for (end, back) in [(config::SIDEBAR_TEXT_MOST, config::SIDEBAR_TEXT_MOST - 1), (config::SIDEBAR_TEXT_LEAST, config::SIDEBAR_TEXT_LEAST + 1)] {
        let (_guard, handle, view) = settings_window(cx, Page::Appearance, &Config { sidebar_text_size: Some(end), ..Config::default() });
        let (picked, _listening) = listen(cx, &view);
        touch(cx, handle, &view, "sidebar-text-size-up");
        touch(cx, handle, &view, "sidebar-text-size-down");
        assert_eq!(*picked.borrow(), [Pick::SidebarTextSize(Some(back))], "at {end} only the arrow that goes back picks");
    }
}

#[gpui_kit::test]
fn the_row_is_the_last_of_the_card_of_the_tab_list(cx: &mut TestAppContext) {
    // The rows before it that are of the list at the side are drawn where the tabs stand in a list.
    let (_guard, handle, view) = settings_window(cx, Page::Appearance, &Config::parse("tabs = \"vertical\"\n").unwrap());
    let items = cx.update_window(handle, |_, window, cx| view.update(cx, |view, cx| flat_items(view.items(Page::Appearance, window, cx)))).expect("the window is open");
    let at = |title: &str| items.iter().position(|item| matches!(item, Item::Row(row) if row.title == title)).unwrap_or_else(|| panic!("{title} is a row of the page"));
    assert_eq!(at("Sidebar text size"), at("Button order") + 1, "the row is the next one after the last of the tab list's rows");
    assert!(at("Tab position") < at("Sidebar text size"), "and the rows about where the list stands are before it");
}

#[gpui_kit::test]
fn the_search_finds_the_row_by_what_a_person_who_wants_bigger_or_smaller_titles_would_type(cx: &mut TestAppContext) {
    let (_guard, handle, view) = settings_window(cx, Page::Terminal, &Config::default());
    for query in ["sidebar text size", "font size", "bigger", "smaller", "titles", "readable"] {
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
        assert!(found.iter().any(|(page, title, ..)| *page == Page::Appearance && *title == "Sidebar text size"), "{query:?}: {found:?}");
    }
}
