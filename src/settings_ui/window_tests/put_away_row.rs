//! The row `Put-away windows` of the Terminal page (`put_away_at`, b4149): a choice of four corners, a list under a chip as every choice of four is, that stands at the foot at the left until the file or a
//! press says another, a press on a corner that picks the one key and nothing else, and a search that finds the row by the words a person has for it.

use super::cursor_rows::into_view;
use super::*;
use crate::config::PutAwayAt;

#[gpui_kit::test]
fn the_terminal_page_has_a_row_for_the_put_away_windows_with_four_corners_and_a_press_on_one_picks_only_its_key(cx: &mut TestAppContext) {
    let (_guard, handle, view) = settings_window(cx, Page::Terminal, &Config::default());
    let (picked, _listening) = listen(cx, &view);
    let boxes = into_view(cx, handle, &view, "select-put-away-at");
    assert!(boxes.has("settings-row-put-away-windows"), "the row is on the Terminal page; what is: {:?}", boxes.0.keys().filter(|name| name.contains("put-away")).collect::<Vec<_>>());
    click(cx, handle, "select-put-away-at");
    let open = drawn(cx, handle);
    for word in ["bottom-left", "top-left", "top-right", "bottom-right"] {
        assert!(open.has(&format!("put-away-at-{word}")), "{word} is one of the four corners; what is: {:?}", open.0.keys().filter(|name| name.contains("put-away")).collect::<Vec<_>>());
    }
    click(cx, handle, "put-away-at-top-right");
    assert_eq!(*picked.borrow(), [Pick::PutAwayAt(PutAwayAt::TopRight)], "a press on a corner picks it, and writes nothing else");
    // One window at a time: the lock of the first is let go before the second is opened.
    drop(_guard);
    let top_right = Config::parse("put_away_at = \"top_right\"\n").unwrap();
    let (_guard, handle, view) = settings_window(cx, Page::Terminal, &top_right);
    let (picked, _listening) = listen(cx, &view);
    into_view(cx, handle, &view, "select-put-away-at");
    click(cx, handle, "select-put-away-at");
    click(cx, handle, "put-away-at-bottom-left");
    assert_eq!(*picked.borrow(), [Pick::PutAwayAt(PutAwayAt::BottomLeft)], "the file's corner is the one that is chosen, and another press picks that one");
}

#[gpui_kit::test]
fn a_search_for_what_the_row_does_finds_it_on_the_terminal_page(cx: &mut TestAppContext) {
    let (_guard, handle, view) = settings_window(cx, Page::Appearance, &Config::default());
    for query in ["put away windows", "minimized", "taskbar", "capsules"] {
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
            hits.iter().any(|(page, found, _)| *page == Page::Terminal && *found == "Put-away windows"),
            "searching for {query:?} finds the row on Terminal: {hits:?}"
        );
    }
}
