//! The row `Sidebar swipe` on the Appearance page (`sidebar_swipe`, build118 t4): three choices (Off, Option, Always) that write the word of the file and
//! nothing else, the sentence under the title that says what the gesture does, and says instead that it does nothing while the tabs are along the top, the
//! line `describe` gives a script, the place of the row (after Tab details, in the group of the tabs) and a search that finds it by the words a person has.

use super::cursor_rows::into_view;
use super::*;
use crate::config::SidebarSwipe;

#[gpui_kit::test]
fn the_appearance_page_has_a_row_for_the_swipe_and_a_press_on_a_choice_writes_that_word(cx: &mut TestAppContext) {
    let config = Config::parse("tabs = \"vertical\"\n").unwrap();
    let (_guard, handle, view) = settings_window(cx, Page::Appearance, &config);
    let (picked, _listening) = listen(cx, &view);
    let line = said(cx, &view);
    assert!(line.contains("sidebar swipe: off"), "it is off until it is turned on: {line}");
    let boxes = drawn(cx, handle);
    for name in ["sidebar-swipe-off", "sidebar-swipe-option", "sidebar-swipe-always", "settings-row-sidebar-swipe"] {
        assert!(boxes.has(name), "{name} is on the Appearance page; what is: {:?}", boxes.0.keys().filter(|name| name.contains("swipe")).collect::<Vec<_>>());
    }
    into_view(cx, handle, &view, "sidebar-swipe-always");
    click(cx, handle, "sidebar-swipe-always");
    into_view(cx, handle, &view, "sidebar-swipe-option");
    click(cx, handle, "sidebar-swipe-option");
    assert_eq!(
        *picked.borrow(),
        [Pick::SidebarSwipe(SidebarSwipe::Always), Pick::SidebarSwipe(SidebarSwipe::WithOption)],
        "a press on a choice writes the word of that choice, and nothing else"
    );
}

#[gpui_kit::test]
fn the_line_for_a_script_says_the_word_and_that_there_is_no_list_with_the_tabs_along_the_top(cx: &mut TestAppContext) {
    let always = Config::parse("tabs = \"vertical\"\nsidebar_swipe = \"always\"\n").unwrap();
    let (guard, _handle, view) = settings_window(cx, Page::Appearance, &always);
    let line = said(cx, &view);
    assert!(line.contains("sidebar swipe: always\n"), "{line}");
    drop(guard);
    let top = Config::parse("tabs = \"horizontal\"\nsidebar_swipe = \"option\"\n").unwrap();
    let (_guard, _handle, view) = settings_window(cx, Page::Appearance, &top);
    let line = said(cx, &view);
    assert!(line.contains("sidebar swipe: option (the tabs are along the top: no list to swipe)"), "{line}");
}

#[gpui_kit::test]
fn the_row_stands_right_after_tab_details_in_the_group_of_the_tabs(cx: &mut TestAppContext) {
    // Mended to the new fact (build242, item 3): `New tab opens` (build115), which stood between Tab details and the gesture of the list (build118), is a row
    // of General now, so the gesture follows Tab details with nothing between.
    let config = Config::parse("tabs = \"vertical\"\n").unwrap();
    let (_guard, handle, view) = settings_window(cx, Page::Appearance, &config);
    let boxes = into_view(cx, handle, &view, "sidebar-swipe-always");
    assert!(!boxes.has("settings-row-new-tab-opens"), "New tab opens is a row of General, not of this page");
    let (details, swipe) = (boxes.at("settings-row-tab-details"), boxes.at("settings-row-sidebar-swipe"));
    // `settings-row-*` is the title of a row (one line in a row that is taller), so the titles of two rows that follow one another are a row apart.
    assert!(swipe.y > details.bottom() - 1.0, "the row is under Tab details: {details:?} {swipe:?}");
    assert!(swipe.y - details.y < 80.0, "and the next row of the group, with nothing between: {details:?} {swipe:?}");
}

#[gpui_kit::test]
fn the_sentence_is_one_short_line_in_the_words_of_the_page_and_changes_with_the_layout(cx: &mut TestAppContext) {
    use super::super::terminal_page::sidebar_swipe_words;
    let _ = cx;
    let (with_list, without) = (sidebar_swipe_words(true), sidebar_swipe_words(false));
    for sentence in [with_list, without] {
        assert!(sentence.chars().count() <= 72, "a sentence that does not wrap in the page: {sentence:?}");
        assert!(!sentence.ends_with('.'), "the page's sentences have no full stop: {sentence:?}");
    }
    assert!(with_list.contains("edge") && with_list.contains("list"), "{with_list:?}");
    assert!(without.contains("Horizontal") && without.contains("no list"), "the row says why it does nothing: {without:?}");
    assert_ne!(with_list, without);
}

#[gpui_kit::test]
fn a_search_for_the_gesture_finds_the_row_on_the_appearance_page(cx: &mut TestAppContext) {
    let (_guard, handle, view) = settings_window(cx, Page::Terminal, &Config::default());
    for query in ["sidebar swipe", "two fingers", "trackpad", "gesture", "swipe"] {
        cx.update_window(handle, |_, window, cx| {
            view.update(cx, |view, cx| {
                view.search.update(cx, |field, cx| field.clear(window, cx));
                view.type_search(query, window, cx);
            })
        })
        .expect("the window is open");
        drawn(cx, handle);
        let hits = cx.update(|cx| view.read(cx).results_shown.clone());
        assert!(
            hits.iter().any(|(page, found, _)| *page == Page::Appearance && *found == "Sidebar swipe"),
            "searching for {query:?} finds the row on Appearance: {hits:?}"
        );
    }
}
