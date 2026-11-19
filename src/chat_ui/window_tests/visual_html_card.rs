//! A block whose language is `visual` (`draw_visuals`): the code that it was written as until the person turns the switch on, and then the card of a page, which in a window with no web view
//! (every window of a test is one) shows its source with the reason. ` ```html ` is code with the switch on, and the switch reaches a Thread that is open without a restart.

use super::*;
use crate::chat::How;
use std::collections::BTreeMap;

const PAGE: &str = "<h1>Hello</h1>\n<p>A page that the agent drew.</p>";

fn thread(fence: &str) -> Vec<Event> {
    vec![
        Event::User { text: "draw it".into(), queued: false, files: Vec::new() },
        Event::Said { text: format!("Here it is:\n\n```{fence}\n{PAGE}\n```\n\nThat is all of it."), fresh: true },
        Event::Done { how: How::Fine, words: "done".into(), secs: 1 },
    ]
}

/// One frame of the window with only what that frame draws named (the probes forget first), and the boxes after it.
fn one_frame(window: &mut Window, cx: &mut App, view: &Entity<ChatView>) -> BTreeMap<String, (f32, f32, f32, f32)> {
    crate::probe::forget();
    view.update(cx, |_, cx| cx.notify());
    window.render_frame(cx);
    boxes_drawn()
}

/// Whether a frame draws the whole block that a prefix names (`chat-visual-`, `chat-code-`): the box that ends in the number, and not a part of one (`chat-visual-copy-3`).
fn has_whole(boxes: &BTreeMap<String, (f32, f32, f32, f32)>, prefix: &str) -> Option<usize> {
    boxes.keys().find_map(|name| name.strip_prefix(prefix)?.parse().ok())
}

/// The window, after a few frames that set the rows and measure them.
fn settled(window: &mut Window, cx: &mut App, view: &Entity<ChatView>) -> BTreeMap<String, (f32, f32, f32, f32)> {
    window.resize(gpui_kit::size(px(860.0), px(700.0)));
    window.bounds_changed(cx);
    let mut boxes = one_frame(window, cx, view);
    for _ in 0..3 {
        boxes = one_frame(window, cx, view);
    }
    boxes
}

#[gpui_kit::test]
fn a_visual_block_is_code_while_the_switch_is_off(cx: &mut TestAppContext) {
    let (_guard, handle, _terminal, view) = chat_window(cx, true, thread("visual"));
    cx.update_window(handle, |_, window, cx| {
        assert!(!view.read(cx).draws_visuals, "off in a Thread that was made with the settings of a test, which say nothing");
        let boxes = settled(window, cx, &view);
        assert!(has_whole(&boxes, "chat-code-").is_some(), "the block is a block of code: {:?}", boxes.keys().filter(|name| name.starts_with("chat-")).collect::<Vec<_>>());
        assert!(has_whole(&boxes, "chat-visual-").is_none(), "and no card of a visual");
    })
    .unwrap();
}

#[gpui_kit::test]
fn with_the_switch_on_it_is_a_card_with_its_source_and_the_ways_to_keep_it(cx: &mut TestAppContext) {
    let (_guard, handle, _terminal, view) = chat_window(cx, true, thread("visual"));
    cx.update_window(handle, |_, window, cx| {
        view.update(cx, |view, cx| view.set_draws_visuals(true, cx));
        let boxes = settled(window, cx, &view);
        let id = has_whole(&boxes, "chat-visual-").unwrap_or_else(|| panic!("the block is the card of a visual: {:?}", boxes.keys().filter(|name| name.starts_with("chat-")).collect::<Vec<_>>()));
        for part in ["source", "preview", "copy", "save"] {
            assert!(boxes.contains_key(&format!("chat-visual-{part}-{id}")), "the head has {part}: {:?}", boxes.keys().filter(|name| name.starts_with("chat-visual")).collect::<Vec<_>>());
        }
        assert!(!boxes.contains_key(&format!("chat-visual-page-{id}")), "this window has no web view, so no place is made for a page");
        assert!(has_whole(&boxes, "chat-code-").is_none(), "the card is the block, and not a block of code beside it");
        let card = boxes[&format!("chat-visual-{id}")];
        assert!(card.2 > 200.0 && card.3 > 60.0, "the card has the width of the column and the height of its head and its source: {card:?}");
    })
    .unwrap();
}

#[gpui_kit::test]
fn a_block_that_says_html_is_code_with_the_switch_on(cx: &mut TestAppContext) {
    let (_guard, handle, _terminal, view) = chat_window(cx, true, thread("html"));
    cx.update_window(handle, |_, window, cx| {
        view.update(cx, |view, cx| view.set_draws_visuals(true, cx));
        let boxes = settled(window, cx, &view);
        assert!(has_whole(&boxes, "chat-code-").is_some(), "html is code: {:?}", boxes.keys().filter(|name| name.starts_with("chat-")).collect::<Vec<_>>());
        assert!(has_whole(&boxes, "chat-visual-").is_none(), "and never a visual");
    })
    .unwrap();
}

#[gpui_kit::test]
fn the_switch_reaches_a_thread_that_is_open_and_turns_the_block_into_a_card_and_back(cx: &mut TestAppContext) {
    let (_guard, handle, _terminal, view) = chat_window(cx, true, thread("visual"));
    cx.update_window(handle, |_, window, cx| {
        let first = settled(window, cx, &view);
        assert!(has_whole(&first, "chat-code-").is_some() && has_whole(&first, "chat-visual-").is_none());
        view.update(cx, |view, cx| view.set_draws_visuals(true, cx));
        let on = settled(window, cx, &view);
        assert!(has_whole(&on, "chat-visual-").is_some() && has_whole(&on, "chat-code-").is_none(), "on: {:?}", on.keys().filter(|name| name.starts_with("chat-")).collect::<Vec<_>>());
        // The same value again changes nothing.
        view.update(cx, |view, cx| view.set_draws_visuals(true, cx));
        let again = settled(window, cx, &view);
        assert_eq!(has_whole(&again, "chat-visual-"), has_whole(&on, "chat-visual-"));
        view.update(cx, |view, cx| view.set_draws_visuals(false, cx));
        let off = settled(window, cx, &view);
        assert!(has_whole(&off, "chat-code-").is_some() && has_whole(&off, "chat-visual-").is_none(), "off again: {:?}", off.keys().filter(|name| name.starts_with("chat-")).collect::<Vec<_>>());
    })
    .unwrap();
}
