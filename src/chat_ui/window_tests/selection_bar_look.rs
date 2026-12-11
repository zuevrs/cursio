//! The bar over a selection of the Thread as it is drawn (build16_selection_bar, the owner's lift of 2026-10-23, Cursor's way): ONE bar, each action
//! its word and then its key as small key caps, a hairline between the two, kept inside the pane that the words are in and never wider than it. What
//! the pictures show is looked at (`golden_selection_bar_*`); the numbers that make them are kept here.

use super::*;
use std::collections::BTreeMap;

/// The boxes drawn with a bar over the answer, in a window `width` points wide and with the pointer let go at `at_x`.
fn bar_in_a_window_of(cx: &mut TestAppContext, width: f32, at_x: f32) -> BTreeMap<String, (f32, f32, f32, f32)> {
    let said = vec![
        Event::User { text: "what is the answer".into(), queued: false, files: Vec::new() },
        Event::Said { text: "The answer is forty-two.".into(), fresh: true },
        Event::Done { how: How::Fine, words: "done".into(), secs: 1 },
    ];
    let (_guard, handle, _terminal, view) = chat_window(cx, true, said);
    cx.update_window(handle, |_, window, cx| {
        window.resize(gpui_kit::size(px(width), px(640.0)));
        window.bounds_changed(cx);
        for _ in 0..3 {
            window.render_frame(cx);
        }
        let (top, bottom) = view.read(cx).spans.borrow().span_of(1).expect("the row of the answer was drawn");
        let at = gpui_kit::point(px(at_x), px((top + bottom) / 2.0));
        view.update(cx, |view, cx| {
            view.picked = Some(cursor::Picked::new("forty-two", at));
            cx.notify();
        });
        window.render_frame(cx);
        frames_of(window, cx)
    })
    .unwrap()
}

#[gpui_kit::test]
fn the_bar_at_the_right_edge_of_the_pane_is_pulled_back_inside_it(cx: &mut TestAppContext) {
    let boxes = bar_in_a_window_of(cx, 860.0, 850.0);
    let (menu, pane) = (boxes["chat-selection-menu"], boxes["chat-transcript"]);
    assert!(menu.0 + menu.2 <= pane.0 + pane.2 - 8.0 + 1.0, "the bar keeps eight points from the pane's edge: {menu:?} in {pane:?}");
    assert!(menu.0 >= pane.0 + 8.0 - 1.0, "and is whole: {menu:?} in {pane:?}");
}

#[gpui_kit::test]
fn in_a_narrow_pane_the_bar_keeps_its_caps_while_they_fit_and_is_never_wider_than_the_pane(cx: &mut TestAppContext) {
    let boxes = bar_in_a_window_of(cx, 300.0, 296.0);
    let (menu, pane) = (boxes["chat-selection-menu"], boxes["chat-transcript"]);
    assert!(boxes.contains_key("chat-selection-quote-keys") && boxes.contains_key("chat-selection-copy-keys"), "the caps fit in 300 points: {menu:?} in {pane:?}");
    assert!(menu.0 >= pane.0 + 8.0 - 1.0 && menu.0 + menu.2 <= pane.0 + pane.2 - 8.0 + 1.0, "inside the pane: {menu:?} in {pane:?}");
}

#[gpui_kit::test]
fn in_a_pane_too_narrow_for_the_caps_the_bar_is_its_two_words_and_the_hairline_and_still_inside_the_pane(cx: &mut TestAppContext) {
    let boxes = bar_in_a_window_of(cx, 200.0, 196.0);
    let (menu, pane) = (boxes["chat-selection-menu"], boxes["chat-transcript"]);
    assert!(!boxes.contains_key("chat-selection-quote-keys") && !boxes.contains_key("chat-selection-copy-keys"), "the caps are what goes first: {:?}", boxes.keys().collect::<Vec<_>>());
    assert!(boxes.contains_key("chat-selection-quote") && boxes.contains_key("chat-selection-copy"), "both actions stay");
    assert!(menu.0 >= pane.0 + 8.0 - 1.0 && menu.0 + menu.2 <= pane.0 + pane.2 - 8.0 + 1.0, "inside the pane: {menu:?} in {pane:?}");
}

#[gpui_kit::test]
fn the_bar_keeps_the_probe_names_that_scripts_click_it_by(cx: &mut TestAppContext) {
    let boxes = bar_in_a_window_of(cx, 860.0, 300.0);
    for name in ["chat-selection-menu", "chat-selection-quote", "chat-selection-copy"] {
        assert!(boxes.contains_key(name), "{name} is drawn: {:?}", boxes.keys().filter(|name| name.starts_with("chat-selection")).collect::<Vec<_>>());
    }
    assert!(!boxes.contains_key("chat-selection-ask"), "the agent is not asked on the user's behalf");
}
