//! The row `Suggest next message` of the Agents page, on the tab Thread in view: whether the empty field of a Thread offers the grey prediction of what is written next, a switch that is on until the file
//! says it is off. It says in a line what it does and what off does, picks `Pick::SuggestNext` on a press, and has no fold to open when the file turns it off. That the
//! search finds the row is the lock-step test of `searchable_of`; what a Thread does with it is `chat_ui/window_tests/suggest_switch.rs`. Nothing is started and nothing is written.

use super::*;

#[gpui_kit::test]
fn the_tab_thread_has_the_row_suggest_next_message_with_words_that_say_what_off_does(cx: &mut TestAppContext) {
    // Mended to the NEW fact (the tabs): the row is in view on the tab Thread and no fold holds it.
    let (_guard, handle, view) = settings_window(cx, Page::Agents, &Config::default());
    super::agents_calm::open_tab(cx, handle, &view, crate::settings_ui::agent_card::Tab::Thread);
    cx.update_window(handle, |_, window, cx| {
        view.update(cx, |view, cx| {
            let items = view.items(Page::Agents, window, cx);
            assert!(!items.iter().any(|item| matches!(item, Item::Advanced(_))), "the tab Thread has no fold");
            let rows: Vec<&Row> = items.iter().filter_map(|item| if let Item::Row(row) = item { Some(row) } else { None }).collect();
            let titles: Vec<&str> = rows.iter().map(|row| row.title).collect();
            assert_eq!(titles.iter().filter(|seen| **seen == "Suggest next message").count(), 1, "one row, titled Suggest next message: {titles:?}");
            // DELETED (rule 8, a pin of look): where the row stood among its neighbours. More is cut into parts now (Undo, Thread, Messages, Sessions), and the row stands in its own part.
            let says = rows.iter().find(|row| row.title == "Suggest next message").and_then(|row| row.detail.as_ref()).map(|(words, _)| words.to_string()).unwrap_or_default();
            assert!(!says.is_empty(), "the row has words under its title");
        })
    })
    .unwrap();
}

#[gpui_kit::test]
fn the_switch_is_on_until_the_file_says_it_is_off_and_a_press_picks_the_other_end(cx: &mut TestAppContext) {
    let (_guard, handle, view) = settings_window(cx, Page::Agents, &Config::default());
    let (picked, _listening) = listen(cx, &view);
    super::agents_calm::open_tab(cx, handle, &view, crate::settings_ui::agent_card::Tab::Thread);
    let boxes = super::thinking_switch::page_down_to(cx, handle, &view, "settings-suggest-next");
    assert!(boxes.has("settings-row-suggest-next-message"), "the row's title is named for the scripts: {:?}", boxes.0.keys().collect::<Vec<_>>());
    // The file says nothing: the prediction is on, so a press turns it off.
    click(cx, handle, "settings-suggest-next");
    assert_eq!(*picked.borrow(), [Pick::SuggestNext(false)]);
    // What that pick writes is the key `suggest_next`, and a config that reads it back has no prediction in the field.
    let written = crate::config_edit::apply("", &Pick::SuggestNext(false).changes()).expect("the pick makes a file");
    assert!(written.contains("suggest_next = false"), "the key and its word: {written}");
    assert!(!Config::parse(&written).expect("the file reads").suggest_next());
    // The file says it is off: a press turns it on.
    let off = Config { suggest_next: Some(false), ..Config::default() };
    cx.update_window(handle, |_, _, cx| view.update(cx, |view, cx| view.show(&off, ThemeChoice::Auto, cx))).unwrap();
    super::thinking_switch::page_down_to(cx, handle, &view, "settings-suggest-next");
    click(cx, handle, "settings-suggest-next");
    assert_eq!(picked.borrow().last(), Some(&Pick::SuggestNext(true)));
}

#[test]
fn no_fold_of_the_agents_page_opens_for_a_file_that_turns_the_prediction_off_because_the_row_is_in_view_on_the_tab_thread() {
    // Mended to the NEW fact (the tabs): the row is in view, so off opens no fold.
    let opens = |file: &str| advanced_set(Page::Agents, &Config::parse(file).expect("a file"), false) == [ADVANCED_AGENTS];
    assert!(!opens("suggest_next = false"), "off is in view on its tab");
    assert!(!opens("suggest_next = true"), "a file that says what is so moves nothing");
    assert!(!opens(""), "an empty file moves nothing");
}
