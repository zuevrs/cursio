//! The foot line stands on the axis of the card (the owner's A933e, his shot of the line under the field: the first chip began a chip's own 8 points after the `+` and the words
//! over it, so the left of the card was three edges). What the first chip of the line shows, its picture or the first letter of its word, begins where the words of every row of the
//! Thread begin, `user_box::TEXT_IN` from the card's edge, which is also where the circle of the `+` of the one row begins; the line's right end is where the send ends. Read by
//! the boxes the window names, in the one row and in the stacked card, at 900 and 640 points. No agent runs: the Thread is told by hand.

use super::composer_and_bar::drawn_with;
use super::composer_axis::{drawn_in, his_thread, with_chain};
use super::*;

#[gpui_kit::test]
fn the_first_chip_of_the_foot_line_shows_what_it_shows_on_the_axis_of_the_plus_and_of_the_words_and_the_line_ends_where_the_send_does(cx: &mut TestAppContext) {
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
                let field = boxes["chat-field"];
                let axis = field.0 + user_box::TEXT_IN;
                // The access chip is the first of the line (the chain is after it), and it shows its picture and its word; what stands first is the picture.
                let chip = *boxes.get("chat-opt-mode").unwrap_or_else(|| panic!("the access chip is in the foot line {when}: {:?}", names_with(&boxes, "chat-")));
                let first = ["chat-opt-mode-mark", "chat-access-words"].iter().filter_map(|name| boxes.get(*name)).map(|at| at.0).fold(f32::MAX, f32::min);
                assert!(first < f32::MAX, "the chip shows a picture or its word {when}: {:?}", names_with(&boxes, "chat-opt-mode"));
                assert!((first - chip.0 - 8.0).abs() <= 0.5, "the chip's own room at its left is 8, so that the line's room is the card's {} less that {when}: its picture at {first}, the chip at {}", user_box::TEXT_IN, chip.0);
                assert!((first - axis).abs() <= 0.5, "the first chip of the foot line shows what it shows {} from the card's edge, with the words, and not {} {when}: {first} against {axis}", user_box::TEXT_IN, first - field.0);
                if shape == "row" {
                    let plus = boxes["chat-attach"];
                    assert!((plus.0 - axis).abs() <= 0.5, "the circle of the `+` and what the foot line shows are on one axis {when}: {} against {axis}", plus.0);
                }
                // The right end: the ring ends where the send does, as its press box ends where the send's circle does.
                // (Mended to the new fact, the owner's A959, P2: with nothing written the round button in Send's place is the microphone.)
                let (ring, send) = (boxes["chat-usage"], boxes.get("chat-send").or_else(|| boxes.get("chat-voice")).copied().unwrap_or_else(|| panic!("the round button ends the row {when}: {:?}", names_with(&boxes, "chat-"))));
                assert!((ring.0 + ring.2 - (send.0 + send.2)).abs() <= 0.5, "the foot line ends where the send ends {when}: {ring:?} {send:?}");
                assert!((ring.3 - field::FOOT_CHIP).abs() <= 0.5 && (chip.3 - field::FOOT_CHIP).abs() <= 0.5, "the chips keep their press box of {} high {when}: {ring:?} {chip:?}", field::FOOT_CHIP);
            }
        }
    })
    .unwrap();
}
