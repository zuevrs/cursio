//! The row `Option-click moves the cursor` on the Terminal page (`alt_click_moves_cursor`, b3631): a switch that is on until the file or a press says off, a press that writes the key and nothing
//! else, and a search that finds the row by the words a person has for it.

use super::cursor_rows::into_view;
use super::*;

#[gpui_kit::test]
fn the_terminal_page_has_a_row_for_the_click_that_moves_the_cursor_that_is_on_and_a_press_turns_it_off_and_on(cx: &mut TestAppContext) {
    let (_guard, handle, view) = settings_window(cx, Page::Terminal, &Config::default());
    let (picked, _listening) = listen(cx, &view);
    let boxes = drawn(cx, handle);
    assert!(boxes.has("alt-click-moves-cursor"), "the switch is on the Terminal page; what is: {:?}", boxes.0.keys().filter(|name| name.contains("click")).collect::<Vec<_>>());
    into_view(cx, handle, &view, "alt-click-moves-cursor");
    click(cx, handle, "alt-click-moves-cursor");
    assert_eq!(*picked.borrow(), [Pick::AltClickMovesCursor(false)], "a press on the switch of a row that is on turns it off, and writes nothing else");
    // One window at a time: the lock of the first is let go before the second is opened.
    drop(_guard);
    let off = Config::parse("[terminal]\nalt_click_moves_cursor = false\n").unwrap();
    let (_guard, handle, view) = settings_window(cx, Page::Terminal, &off);
    let (picked, _listening) = listen(cx, &view);
    into_view(cx, handle, &view, "alt-click-moves-cursor");
    click(cx, handle, "alt-click-moves-cursor");
    assert_eq!(*picked.borrow(), [Pick::AltClickMovesCursor(true)]);
}

#[gpui_kit::test]
fn a_search_for_what_the_row_does_finds_it_on_the_terminal_page(cx: &mut TestAppContext) {
    let (_guard, handle, view) = settings_window(cx, Page::Appearance, &Config::default());
    for query in ["option click", "reposition cursor", "move the cursor"] {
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
            hits.iter().any(|(page, found, _)| *page == Page::Terminal && *found == "Option-click moves the cursor"),
            "searching for {query:?} finds the row on Terminal: {hits:?}"
        );
    }
}
