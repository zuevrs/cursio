//! Settings, General: the switch `Hide private info` (`hide_private`). It is behind a fold, with the questions that a press asks first, and never first; a press
//! picks the key the other way from what the file has; and the search finds it by what a person who is about to share a screen would type.

use super::cursor_rows::into_view;
use super::*;

const ROW: &str = "settings-row-hide-private-info";

#[gpui_kit::test]
fn a_press_on_the_switch_picks_the_key_the_other_way_from_what_the_file_has(cx: &mut TestAppContext) {
    for (text, want) in [("", true), ("hide_private = false\n", true), ("hide_private = true\n", false)] {
        let (_guard, handle, view) = settings_window(cx, Page::General, &Config::parse(text).unwrap());
        let (picked, _listening) = listen(cx, &view);
        let boxes = drawn_to(cx, handle, &view, "hide-private");
        for name in ["hide-private", ROW] {
            assert!(boxes.has(name), "{name} is on the General page; what is: {:?}", boxes.0.keys().filter(|name| name.contains("hide") || name.starts_with("settings-row")).collect::<Vec<_>>());
        }
        into_view(cx, handle, &view, "hide-private");
        click(cx, handle, "hide-private");
        assert_eq!(*picked.borrow(), [Pick::HidePrivate(want)], "a press with {text:?} in the file");
    }
}

#[gpui_kit::test]
fn the_switch_is_behind_a_fold_with_the_questions_that_ask_first_and_is_never_the_first_row_of_the_page(cx: &mut TestAppContext) {
    let (_guard, handle, view) = settings_window(cx, Page::General, &Config::default());
    let items = cx.update_window(handle, |_, window, cx| view.update(cx, |view, cx| view.items(Page::General, window, cx))).expect("the window is open");
    // Mended to the new fact (the page in the calm shape): the switch was the last row of the first card, and is behind a fold now. MENDED again (the page is cut in four groups): the fold is
    // `Confirmations & privacy`, the three questions that a press asks first and this switch last of them, where a person who is about to share a screen looks once; the rows before it are what is set more often.
    let before: Vec<&str> = items.iter().filter_map(|item| if let Item::Row(row) = item { Some(row.title) } else { None }).collect();
    let behind: Vec<&str> = items.iter().find_map(|item| if let Item::Advanced(more) = item { Some(titles_of(&more.items)) } else { None }).expect("the page has a More");
    assert!(behind.contains(&"Hide private info") && !before.contains(&"Hide private info"), "the row is behind More: {before:?} {behind:?}");
    assert_ne!(behind.first(), Some(&"Hide private info"), "the row is never the first of what is behind it: {behind:?}");
    assert!(before.len() >= 2, "rows of the page stand before it: {before:?}");
    // MENDED to the new fact (the page is cut in four groups): the words over the rows are `Startup`, `Window` (a Mac's own), `New tab` and `Language & icon`, after the line of the updates.
    let words = 3 + usize::from(!mac_only::hides_rows());
    assert_eq!(items.iter().filter(|item| matches!(item, Item::Heading(_))).count(), words, "the page has the words of its groups, and none over a group that the system does not have");
}

#[gpui_kit::test]
fn the_search_finds_the_switch_by_what_a_person_about_to_share_a_screen_would_type(cx: &mut TestAppContext) {
    let (_guard, handle, view) = settings_window(cx, Page::Appearance, &Config::default());
    for query in ["hide emails", "screen share", "custom model names", "streaming", "hide-private", "privacy"] {
        cx.update_window(handle, |_, window, cx| {
            view.update(cx, |view, cx| {
                view.search.update(cx, |field, cx| field.clear(window, cx));
                view.type_search(query, window, cx);
            })
        })
        .expect("the window is open");
        drawn(cx, handle);
        let hits = cx.update(|cx| view.read(cx).results_shown.clone());
        assert!(hits.iter().any(|(page, found, ..)| *page == Page::General && *found == "Hide private info"), "searching for {query:?} finds the switch on General: {hits:?}");
    }
}