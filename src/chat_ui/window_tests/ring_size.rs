//! The ring of the context is 14 points (the owner's A933f, his shot of the foot line: the ring was the biggest thing in it, 18 points among words of 12 and marks of 14), and the
//! button that holds it keeps the press box of the whole line, 20 (it was 24, and the line is 20 now: the ring still stands in the middle of it, with 3 points round it), with the ring in the middle of it. Read by the boxes the window names, in the one row and in the stacked card.
//! No agent runs: the Thread is told by hand.

use super::composer_and_bar::drawn_with;
use super::composer_axis::{drawn_in, his_thread, with_chain};
use super::*;

#[gpui_kit::test]
fn the_ring_of_the_context_is_14_points_in_a_button_that_keeps_the_press_box_of_the_foot_line(cx: &mut TestAppContext) {
    let mut told = his_thread();
    told.push(Event::Usage { used: 12_000, size: 100_000, cost: None });
    let (_guard, handle, _terminal, view) = chat_window(cx, true, told);
    with_chain(cx, &view);
    cx.update_window(handle, |_, window, cx| {
        for width in [900.0f32, 640.0] {
            drawn_in(window, cx, width);
            for (words, shape) in [("", "row"), ("one\ntwo", "stacked")] {
                let boxes = drawn_with(&view, words, window, cx);
                let when = format!("in the {shape} at {width} points");
                let ring = *boxes.get("chat-context-ring-mark").unwrap_or_else(|| panic!("the ring is drawn {when}: {:?}", names_with(&boxes, "chat-")));
                assert!((ring.2 - 14.0).abs() <= 0.5 && (ring.3 - 14.0).abs() <= 0.5, "the ring is 14 points {when}: {ring:?}");
                let button = boxes["chat-usage"];
                assert!((button.2 - field::FOOT_CHIP).abs() <= 0.5 && (button.3 - field::FOOT_CHIP).abs() <= 0.5, "its button is the press box of the foot line, {} points {when}: {button:?}", field::FOOT_CHIP);
                assert!(((ring.0 + ring.2 / 2.0) - (button.0 + button.2 / 2.0)).abs() <= 0.5 && ((ring.1 + ring.3 / 2.0) - (button.1 + button.3 / 2.0)).abs() <= 0.5, "the ring is in the middle of its button {when}: {ring:?} {button:?}");
            }
        }
    })
    .unwrap();
}
