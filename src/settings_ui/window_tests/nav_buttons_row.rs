//! The row `Show back and forward buttons` of the Appearance page (`nav_buttons`, b4145): a switch that is off until the file says otherwise, a press on it picks its key and writes nothing else, and
//! the search finds the row by the words a person has for it. What the window does with the key is read in `workspace/nav_buttons_tests.rs`.

use super::cursor_rows::into_view;
use super::*;

#[gpui_kit::test]
fn the_switch_is_off_to_begin_with_a_press_turns_it_on_and_the_file_read_back_turns_it_off(cx: &mut TestAppContext) {
    let (_guard, handle, view) = settings_window(cx, Page::Appearance, &Config::default());
    let (picked, _listening) = listen(cx, &view);
    let boxes = into_view(cx, handle, &view, "nav-buttons");
    assert!(
        boxes.has("settings-row-show-back-and-forward-buttons"),
        "the row is named for the scripts; what is: {:?}",
        boxes.0.keys().filter(|name| name.starts_with("settings-row-show-")).collect::<Vec<_>>()
    );
    click(cx, handle, "nav-buttons");
    assert_eq!(*picked.borrow(), [Pick::NavButtons(true)], "a press says only its own key, and the file says nothing: the switch was off");
    let written = crate::config_edit::apply("theme = \"dark\"\n", &picked.borrow()[0].changes()).unwrap();
    assert!(written.contains("theme = \"dark\""), "what the file had is as it was: {written}");
    assert!(Config::parse(&written).unwrap().nav_buttons, "{written}");
    // The file says it is on: a press turns it off.
    drop(_guard);
    let on = Config::parse("nav_buttons = true\n").unwrap();
    let (_guard, handle, view) = settings_window(cx, Page::Appearance, &on);
    let (picked, _listening) = listen(cx, &view);
    into_view(cx, handle, &view, "nav-buttons");
    click(cx, handle, "nav-buttons");
    assert_eq!(*picked.borrow(), [Pick::NavButtons(false)]);
}

#[gpui_kit::test]
fn the_row_says_what_the_buttons_do_and_the_search_finds_it(cx: &mut TestAppContext) {
    let (_guard, handle, view) = settings_window(cx, Page::Appearance, &Config::default());
    let items = cx.update_window(handle, |_, window, cx| view.update(cx, |view, cx| flat_items(view.items(Page::Appearance, window, cx)))).expect("the window is open");
    let row = items
        .iter()
        .filter_map(|item| if let Item::Row(row) = item { Some(row) } else { None })
        .find(|row| row.title.to_lowercase().contains("back and forward"))
        .expect("the page has the row");
    let detail = row.detail.as_ref().map(|(words, _)| words.to_lowercase()).expect("the row says what it does");
    assert!(detail.contains("back") && detail.contains("forward"), "{detail}");
    for query in ["back and forward", "forward buttons", "chevrons"] {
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
            hits.iter().any(|(page, title, ..)| *page == Page::Appearance && title.to_lowercase().contains("back and forward")),
            "searching for {query:?} finds the row on Appearance: {hits:?}"
        );
    }
}
