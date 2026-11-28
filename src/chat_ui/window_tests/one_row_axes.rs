//! The two axes of the one row (his A1037g: the card of the writing line did not stand even by its paddings, and what he meant was the horizontal ones of the ONE ROW, not the stacked card).
//! Read by the boxes the window draws, as they are laid out and not rounded to a point, at four widths: in the one row the `+` and the round button that ends the row (Send, Stop, or the
//! microphone that stands in Send's place) are as far from the card's two edges as each other, and the stacked card keeps the 8 points that it had at both sides; so does a one row that has no
//! `+` (a Thread on another computer cannot attach). The half of this file that read where the first chip of the strip over the field stood (its dot over the `+`, its words where the field's begin)
//! is gone with the strip (his A1146: the row over the field is a row of outline pills now, `foot_chips`, with no axes of the field to stand on, and `foot_row::lead` is gone).

use super::composer_and_bar::{boxes_drawn, drawn_with};
use super::composer_axis::drawn_in;
use super::field_glide::box_of;
use super::*;
use crate::chat::How;

type Box4 = (f32, f32, f32, f32);

/// What a pixel of the test window is, in points: a disc that is not whole (26.84) is drawn whole there, so its place is read to within it.
const PIXEL: f32 = 0.6;

/// A box that the last frame named, as it was laid out: `probe::all` prints whole points, and the sides of the card are held to half of one.
fn at(name: &str) -> Option<Box4> {
    crate::probe::drawn_of(name).map(|(x, y, width, height, ..)| (x, y, width, height))
}

/// Says in `faults` that `got` is not `wanted`, to within `by` points.
fn near(faults: &mut Vec<String>, what: String, got: f32, wanted: f32, by: f32) {
    if (got - wanted).abs() > by {
        faults.push(format!("{what}: {got:.2} and not {wanted:.2}"));
    }
}

/// A turn that ended and left nothing running.
fn a_quiet_turn() -> Vec<Event> {
    vec![
        Event::User { text: "hello".into(), queued: false, files: Vec::new() },
        Event::Said { text: "Hello.".into(), fresh: true },
        Event::Done { how: How::Fine, words: "done".into(), secs: 1 },
    ]
}

/// The one row at `width`: the `+`'s disc and the last disc are as far from the card's two edges as each other (12 points, the `+`'s box being `SIDE` in and the disc filling it).
fn the_row(window: &mut Window, cx: &mut App, width: f32, faults: &mut Vec<String>) {
    drawn_in(window, cx, width);
    let when = format!("one row, {width} points");
    let field = box_of("chat-field");
    if (field.3 - field::ONE_ROW).abs() > 0.5 {
        faults.push(format!("{when}: the card is not the one row: {field:?}"));
        return;
    }
    let (Some(plus), Some(last)) = (at("chat-attach-circle"), ["chat-send-circle", "chat-stop-circle", "chat-voice-circle"].into_iter().find_map(at)) else {
        faults.push(format!("{when}: the discs of the row are not drawn: {:?}", names_with(&boxes_drawn(), "chat-")));
        return;
    };
    let (from_left, from_right) = (plus.0 - field.0, field.0 + field.2 - (last.0 + last.2));
    // The `+`'s box is `SIDE` in and its disc is in the middle of the box (the disc fills its 24); the last disc is its mirror.
    let disc_in = field::PLUS_INSET + field::SIDE_CONTROLS + (field::CONTROLS - field::PLUS_CIRCLE) / 2.0;
    near(faults, format!("{when}: the `+`'s disc from the card's left edge"), from_left, disc_in, PIXEL);
    near(faults, format!("{when}: the last disc from the card's right edge"), from_right, disc_in, PIXEL);
    near(faults, format!("{when}: the last disc is as far from the card's right edge as the `+`'s disc is from its left"), from_right, from_left, 0.5);
}

/// The stacked card at `width`: the `+` and the round button that ends the row are `SIDE_CONTROLS` from the card's two edges as they were.
fn the_stacked_card(view: &Entity<ChatView>, window: &mut Window, cx: &mut App, width: f32, faults: &mut Vec<String>) {
    drawn_in(window, cx, width);
    drawn_with(view, "one\ntwo", window, cx);
    let when = format!("stacked card, {width} points");
    let field = box_of("chat-field");
    if field.3 <= field::ONE_ROW + 0.5 {
        faults.push(format!("{when}: the card is not stacked: {field:?}"));
        return;
    }
    let (Some(plus), Some(send)) = (at("chat-attach"), at("chat-send")) else {
        faults.push(format!("{when}: the `+` or Send is not drawn: {:?}", names_with(&boxes_drawn(), "chat-")));
        return;
    };
    near(faults, format!("{when}: the `+`'s box from the card's left edge"), plus.0 - field.0, field::SIDE_CONTROLS, 0.5);
    near(faults, format!("{when}: Send's box from the card's right edge"), field.0 + field.2 - (send.0 + send.2), field::SIDE_CONTROLS, 0.5);
    // The field is written empty again for what comes next.
    drawn_with(view, "", window, cx);
}

#[gpui_kit::test]
fn in_the_one_row_the_two_round_buttons_are_as_far_from_the_card_as_each_other_and_the_stacked_card_keeps_its_eight(cx: &mut TestAppContext) {
    let (_guard, handle, _terminal, view) = chat_window(cx, true, a_quiet_turn());
    let mut faults = Vec::new();
    cx.update_window(handle, |_, window, cx| {
        for width in [900.0f32, 640.0, 420.0, 300.0] {
            the_row(window, cx, width, &mut faults);
        }
        for width in [900.0f32, 300.0] {
            the_stacked_card(&view, window, cx, width, &mut faults);
        }
    })
    .unwrap();
    // A Thread on another computer cannot attach: its row has no `+`.
    cx.update_window(handle, |_, window, cx| {
        view.update(cx, |view, cx| {
            view.local = false;
            view.sync(cx);
        });
        drawn_in(window, cx, 900.0);
        if at("chat-attach").is_some() {
            faults.push("one row without a `+`, 900 points: a Thread on another computer has a `+`".to_string());
        }
    })
    .unwrap();
    assert!(faults.is_empty(), "the axes of the one row are not what they are said to be:\n{}", faults.join("\n"));
}
