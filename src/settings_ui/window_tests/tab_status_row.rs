//! The row `Show activity in tabs` of the Appearance page (b3179, key `tab_status`): a switch that is on until the file says otherwise, a press picks its key and writes nothing else, the readout says what the
//! file has, the sentence under the title says what it takes away, and the search finds the row.

use super::cursor_rows::into_view;
use super::*;

#[gpui_kit::test]
fn the_switch_is_on_to_begin_with_a_press_turns_it_off_and_a_second_press_turns_it_on(cx: &mut TestAppContext) {
    let (_guard, handle, view) = settings_window(cx, Page::Appearance, &Config::default());
    let (picked, _listening) = listen(cx, &view);
    let boxes = into_view(cx, handle, &view, "tab-status");
    assert!(boxes.has("tab-status"), "the switch is on the Appearance page; what is: {:?}", boxes.0.keys().filter(|name| name.contains("tab-")).collect::<Vec<_>>());
    assert!(said(cx, &view).contains("tab status: on"), "{}", said(cx, &view));
    click(cx, handle, "tab-status");
    assert_eq!(*picked.borrow(), [Pick::TabStatus(false)], "a press says only its own key");
    // What the press writes, read back as the window reads the file.
    let written = crate::config_edit::apply("theme = \"dark\"\n", &Pick::TabStatus(false).changes()).unwrap();
    assert!(written.contains("theme = \"dark\""), "what the file had is as it was: {written}");
    assert!(!Config::parse(&written).unwrap().tab_status, "{written}");
    // The file says it is off: the page says so, and a press turns it on.
    let off = Config { tab_status: false, ..Config::default() };
    cx.update_window(handle, |_, _, cx| view.update(cx, |view, cx| view.show(&off, ThemeChoice::Auto, cx))).unwrap();
    drawn(cx, handle);
    assert!(said(cx, &view).contains("tab status: off"), "{}", said(cx, &view));
    assert!(said(cx, &view).contains("tab bounce: off"), "the other switches of the tabs are not touched: {}", said(cx, &view));
    into_view(cx, handle, &view, "tab-status");
    click(cx, handle, "tab-status");
    assert_eq!(*picked.borrow(), [Pick::TabStatus(false), Pick::TabStatus(true)]);
}

#[gpui_kit::test]
fn the_row_says_what_it_takes_away_and_the_search_finds_it(cx: &mut TestAppContext) {
    let (_guard, handle, view) = settings_window(cx, Page::Appearance, &Config::default());
    let items = cx.update_window(handle, |_, window, cx| view.update(cx, |view, cx| flat_items(view.items(Page::Appearance, window, cx)))).expect("the window is open");
    let row = items
        .iter()
        .filter_map(|item| if let Item::Row(row) = item { Some(row) } else { None })
        .find(|row| row.title.to_lowercase().contains("activity in tabs"))
        .expect("the page has the row");
    let detail = row.detail.as_ref().map(|(words, _)| words.to_lowercase()).expect("the row says what it does");
    assert!(detail.contains("dot") && detail.contains("tab"), "{detail}");
    for query in ["activity in tabs", "working dots", "tab status", "hide marks"] {
        cx.update_window(handle, |_, window, cx| {
            view.update(cx, |view, cx| {
                view.search.update(cx, |field, cx| field.clear(window, cx));
                view.type_search(query, window, cx);
            })
        })
        .expect("the window is open");
        drawn(cx, handle);
        let hits = cx.update(|cx| view.read(cx).results_shown.clone());
        assert!(hits.iter().any(|(page, title, ..)| *page == Page::Appearance && title.to_lowercase().contains("activity in tabs")), "searching for {query:?} finds the row on Appearance: {hits:?}");
    }
}
