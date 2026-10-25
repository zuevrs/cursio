//! The strip that held only the Find button is gone from the Thread (design19_find_strip): the list stands at the top of the Thread's column,
//! the first row one margin under it, and the bar of the find, where it is open, is the first thing in the column. Where the button is now
//! (a sign in the head of the pane, before the switch to the Terminal) is `workspace::pane_view::find_tests`.

use super::*;

/// The Thread of a first question and its answer, as the window draws it at the width a Thread is read at.
fn a_short_thread() -> Vec<Event> {
    vec![
        Event::User { text: "Which file calls new()?".into(), queued: false, files: Vec::new() },
        Event::Said { text: "src/main.rs calls it twice.".into(), fresh: true },
        Event::Done { how: crate::chat::How::Fine, words: "done".into(), secs: 1 },
    ]
}

#[gpui_kit::test]
fn a_thread_has_no_strip_over_its_list_and_its_first_row_stands_one_margin_under_the_top(cx: &mut TestAppContext) {
    let (_guard, handle, _terminal, _view) = chat_window(cx, true, a_short_thread());
    cx.update_window(handle, |_, window, cx| {
        let boxes = drawn_boxes(window, cx);
        let (column, list, first) = (boxes["chat"], boxes["chat-transcript"], boxes["msg-row-0"]);
        // The list starts where the column does: there is no row over it that holds a button.
        assert_eq!(list.1, column.1, "the list starts at the top of the column: {column:?} {list:?}");
        // And the first row is one margin of the type table below the top: the 8 points of the strip's padding are not a gap that stayed.
        assert_eq!(first.1 - list.1, S4, "the first row stands {} points under the top of the list", first.1 - list.1);
        assert!(!boxes.contains_key("chat-find-open"), "the find button is not drawn by the Thread: {:?}", boxes.keys().collect::<Vec<_>>());
    })
    .unwrap();
}

#[gpui_kit::test]
fn the_bar_of_the_find_is_the_first_thing_in_the_column_where_it_is_open_and_shutting_it_gives_the_top_back(cx: &mut TestAppContext) {
    let (_guard, handle, _terminal, view) = chat_window(cx, true, a_short_thread());
    cx.update_window(handle, |_, window, cx| {
        let shut = drawn_boxes(window, cx);
        view.update(cx, |view, cx| view.open_find(window, cx));
        let open = drawn_boxes(window, cx);
        let (column, bar, list) = (open["chat"], open["chat-find-bar"], open["chat-transcript"]);
        // The probe of the bar is the box inside its 1-point border: the bar itself is one point out on each side.
        let (top, height) = (bar.1 - 1.0, bar.3 + 2.0);
        // The bar stands under its own top padding, with nothing over it, and the list is under it.
        assert_eq!(top - column.1, S2, "the bar is the first thing in the column: {column:?} {bar:?}");
        assert_eq!(height, FIND_BAR, "the bar keeps its height: {bar:?}");
        assert_eq!(list.1 - column.1, S2 + FIND_BAR, "the bar takes its own height and its padding, and nothing for a strip: {bar:?} {list:?}");
        // Shut, the list is at the top again, as it was.
        view.update(cx, |view, cx| view.close_find(window, cx));
        let again = drawn_boxes(window, cx);
        assert_eq!(again["chat-transcript"].1, shut["chat-transcript"].1);
        assert!(!again.contains_key("chat-find-bar"));
    })
    .unwrap();
}

#[gpui_kit::test]
fn an_empty_thread_draws_no_strip_either(cx: &mut TestAppContext) {
    let (_guard, handle, _terminal, _view) = chat_window(cx, true, Vec::new());
    cx.update_window(handle, |_, window, cx| {
        let boxes = drawn_boxes(window, cx);
        assert!(!boxes.contains_key("chat-find-open"), "{:?}", boxes.keys().collect::<Vec<_>>());
        // The field stays in the middle block that it stood in: nothing above it asked for a row.
        assert!(boxes.contains_key("chat-field"), "{:?}", boxes.keys().collect::<Vec<_>>());
    })
    .unwrap();
}
