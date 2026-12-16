//! Settings, Appearance, `Button order`: the row of the card `Tab list` after the rows about the list (`list_buttons`; `Sidebar text size` follows it). Two words, Standard (the buttons of the list's head and foot as they always stood) and Reversed (both rows turned
//! round). A press picks that word and writes nothing else, the file it writes says the same word back, the readout says it, and the search finds the row by what a person who wants the buttons the other
//! way round would type.

use super::keyboard_page::touch;
use super::*;
use crate::config::ListButtons;

/// The file `text` with the tabs in a list at the side: the row is of the list, so it is drawn only there (`hung::HUNG`).
fn in_a_list(text: &str) -> Config {
    Config::parse(&format!("tabs = \"vertical\"\n{text}")).unwrap()
}

#[gpui_kit::test]
fn the_row_is_the_one_after_the_rows_about_the_list_and_has_a_probe_name_and_its_two_words(cx: &mut TestAppContext) {
    let (_guard, handle, view) = settings_window(cx, Page::Appearance, &in_a_list(""));
    let items = cx.update_window(handle, |_, window, cx| view.update(cx, |view, cx| flat_items(view.items(Page::Appearance, window, cx)))).expect("the window is open");
    let at = |title: &str| items.iter().position(|item| matches!(item, Item::Row(row) if row.title == title)).unwrap_or_else(|| panic!("{title} is a row of the page"));
    // Mended to the new fact (the row `Project order`, key `project_order`): it stands right after `Model under Threads`, for both are about what the list shows, and `Button order` follows it.
    assert_eq!(at("Project order"), at("Model under Threads") + 1, "the order of the projects is the row after the rows about what the list says");
    assert_eq!(at("Button order"), at("Project order") + 1, "and the row is the one after the rows about the list");
    assert!(at("Button order") > at("Tab list"), "and it is not one of the first rows of the page");
    let boxes = drawn(cx, handle);
    for name in ["settings-row-button-order", "list-buttons-standard", "list-buttons-reversed"] {
        assert!(boxes.has(name), "{name} is on the Appearance page; what is: {:?}", boxes.0.keys().filter(|name| name.contains("button")).collect::<Vec<_>>());
    }
}

#[gpui_kit::test]
fn a_press_picks_that_word_and_the_file_it_writes_says_it_back(cx: &mut TestAppContext) {
    let (_guard, handle, view) = settings_window(cx, Page::Appearance, &in_a_list(""));
    let (picked, _listening) = listen(cx, &view);
    for (name, word) in [("list-buttons-reversed", ListButtons::Reversed), ("list-buttons-standard", ListButtons::Standard)] {
        touch(cx, handle, &view, name);
        assert_eq!(picked.borrow().last(), Some(&Pick::ListButtons(word)), "a press on {name} picks its word and nothing else");
        let written = crate::config_edit::apply("theme = \"dark\"\n", &Pick::ListButtons(word).changes()).unwrap();
        assert!(written.contains("theme = \"dark\""), "what the file had is as it was: {written}");
        assert_eq!(Config::parse(&written).unwrap().list_buttons, word, "{written}");
    }
    assert_eq!(picked.borrow().len(), 2, "one pick for each press: {:?}", picked.borrow());
}

#[gpui_kit::test]
fn the_readout_says_the_word_the_file_has(cx: &mut TestAppContext) {
    for (text, word) in [("", "standard"), ("list_buttons = \"reversed\"\n", "reversed")] {
        let (_guard, _handle, view) = settings_window(cx, Page::Appearance, &in_a_list(text));
        assert!(said(cx, &view).contains(&format!("list buttons: {word}\n")), "{text:?}: {}", said(cx, &view));
        // The other rows of the page say what they said.
        assert!(said(cx, &view).contains("pane style: comfortable"), "{}", said(cx, &view));
    }
}

#[gpui_kit::test]
fn the_search_finds_the_row_by_what_a_person_who_wants_the_buttons_the_other_way_round_would_type(cx: &mut TestAppContext) {
    let (_guard, handle, view) = settings_window(cx, Page::Terminal, &in_a_list(""));
    for query in ["button order", "reverse buttons", "flip buttons", "mirror", "list head foot"] {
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
        assert!(found.iter().any(|(page, title, ..)| *page == Page::Appearance && *title == "Button order"), "{query:?}: {found:?}");
    }
}

#[gpui_kit::test]
fn with_the_tabs_along_the_top_the_page_has_no_such_row_and_the_search_does_not_find_one(cx: &mut TestAppContext) {
    let strip = Config::parse("tabs = \"horizontal\"\n").unwrap();
    let (_guard, handle, view) = settings_window(cx, Page::Appearance, &strip);
    let items = cx.update_window(handle, |_, window, cx| view.update(cx, |view, cx| flat_items(view.items(Page::Appearance, window, cx)))).expect("the window is open");
    assert!(
        !items.iter().any(|item| matches!(item, Item::Row(row) if row.title == "Button order")),
        "a list that is not there has no buttons to put in order"
    );
    let titles: Vec<&str> = cx.update(|cx| view.read(cx).searchable_of(Page::Appearance)).into_iter().map(|(title, ..)| title).collect();
    assert!(!titles.contains(&"Button order"), "and the search does not find a row that is not drawn: {titles:?}");
}
