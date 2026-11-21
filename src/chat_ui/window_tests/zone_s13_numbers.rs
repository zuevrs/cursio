//! The composer's numbers: the card's one row, the model's chip, the round buttons, the room over the first line, how far the field grows and the line under it.
//! Each is read by the boxes the window names, as the last frame laid them out (`probe::drawn_of` keeps the hundredths that `probe::all` rounds away), and the sums that stand behind them by the
//! constants themselves. The numbers are the reference window's: the one row 40 with controls of 24, the editor's 8 over and under, a field that grows to three quarters of its pane and no more than
//! 420, a line under the field 20 high with its words at 13 on a line of 18. The relations of the owner's earlier words stand with them and are read at the new heights: the words and the `+` on one
//! axis (A933e), the `+` and the round buttons of one size (A964e, A1028), the two round buttons of the one row as far from the card's edges as each other (A1037g), one kind of chip for the line
//! under the field (A959). No agent runs: the Thread is told by hand.

use super::composer_and_bar::{boxes_drawn, drawn_with};
use super::composer_axis::{drawn_in, his_thread, with_chain};
use super::field_glide::settle;
use super::*;

type Boxes = std::collections::BTreeMap<String, (f32, f32, f32, f32)>;
type Box4 = (f32, f32, f32, f32);

/// What a pixel of the test window is, in points: a size that is not whole is drawn whole there, so what is read of a disc is held to within it.
const PIXEL: f32 = 0.6;

/// The box of a named control as the last frame laid it out, to the hundredth of a point.
fn at(name: &str) -> Box4 {
    let (x, y, width, height, ..) = crate::probe::drawn_of(name).unwrap_or_else(|| panic!("{name} is drawn: {:?}", names_with(&boxes_drawn(), "chat-")));
    (x, y, width, height)
}

/// The window `width` by `height`, drawn until it settles (the pane is measured one frame after the card), and the boxes of what is named in it.
fn drawn_at(window: &mut Window, cx: &mut App, width: f32, height: f32) -> Boxes {
    window.resize(gpui_kit::size(px(width), px(height)));
    window.bounds_changed(cx);
    for _ in 0..4 {
        window.render_frame(cx);
    }
    settle(window, cx);
    crate::probe::forget();
    window.render_frame(cx);
    boxes_drawn()
}

// ==== item 1: the one row ====

/// The one row is the controls' 24 with 8 over them and 8 under: 40, where it was 44 with controls of 28. The boxes that are clicked in the bar and Send's are the same number, so that the row has one
/// height of control.
#[test]
fn the_one_row_is_the_controls_24_with_8_over_and_under_so_40_and_the_boxes_of_the_bar_and_of_send_are_24() {
    assert_eq!(field::CONTROLS, 24.0, "the round buttons and the chips of the card are 24 across and high");
    assert_eq!(field::ONE_ROW, 40.0, "the controls' 24 with SIDE_CONTROLS over and under");
    assert_eq!(field::rest_height(field::Shape::OneRow), 40.0, "an empty field is the one row");
    assert_eq!((slots::HEIGHT, cards::SEND), (24.0, 24.0), "the boxes that are clicked in the bar and Send's follow the controls' number");
}

/// The card at rest is drawn 40 high, and the `+`, the model's chip and the round button of the row are 24 high, at the usual width, in his case and at 300 points.
#[gpui_kit::test]
fn the_card_at_rest_is_drawn_40_high_with_the_plus_the_model_s_chip_and_the_round_button_24_high(cx: &mut TestAppContext) {
    let (_guard, handle, _terminal, view) = chat_window(cx, true, his_thread());
    with_chain(cx, &view);
    cx.update_window(handle, |_, window, cx| {
        for width in [900.0f32, 640.0, 300.0] {
            drawn_in(window, cx, width);
            let boxes = drawn_with(&view, "", window, cx);
            let when = format!("at {width} points");
            let field = boxes["chat-field"];
            assert!((field.3 - 40.0).abs() <= 0.5, "the card at rest is the row of 40 {when}, not {} high: {field:?}", field.3);
            for name in ["chat-attach", "chat-setting-model", "chat-voice"] {
                let control = *boxes.get(name).unwrap_or_else(|| panic!("{name} is drawn {when}: {:?}", names_with(&boxes, "chat-")));
                assert!((control.3 - 24.0).abs() <= 0.5, "{name} is {} high {when}, and a control of the card is 24: {control:?}", control.3);
            }
            for name in ["chat-attach", "chat-voice"] {
                assert!((boxes[name].2 - 24.0).abs() <= 0.5, "{name} is {} wide {when}, and a round button is 24 across", boxes[name].2);
            }
        }
    })
    .unwrap();
}

// ==== item 3: the discs ====

/// What is wrong with the row's two discs in a frame: both are 24 across (the click box, with nothing left over), 0.60 of the one row, and each stands 12 from the card's own edge, the `+` at the
/// left and `last` at the right.
fn the_discs(boxes: &Boxes, last: &str, when: &str, faults: &mut Vec<String>) {
    let field = boxes["chat-field"];
    if (field.3 - 40.0).abs() > 0.5 {
        faults.push(format!("{when}: the card is not the one row of 40: {field:?}"));
        return;
    }
    let (Some(&plus), Some(&end)) = (boxes.get("chat-attach-circle"), boxes.get(&format!("{last}-circle"))) else {
        faults.push(format!("{when}: the discs of the row are not drawn: {:?}", names_with(boxes, "chat-")));
        return;
    };
    for (name, disc) in [("the `+`", plus), (last, end)] {
        if (disc.2 - 24.0).abs() > PIXEL || (disc.3 - 24.0).abs() > PIXEL {
            faults.push(format!("{when}: the disc of {name} is {} by {}, and the four round buttons are one disc of 24: {disc:?}", disc.2, disc.3));
        }
        let share = disc.2 / field.3;
        if !(0.59..=0.62).contains(&share) {
            faults.push(format!("{when}: the disc of {name} is {share:.3} of the row, and the `+`'s is 0.60 to 0.61"));
        }
    }
    let (from_left, from_right) = (plus.0 - field.0, field.0 + field.2 - (end.0 + end.2));
    if (from_left - 12.0).abs() > PIXEL || (from_right - 12.0).abs() > PIXEL {
        faults.push(format!("{when}: the discs stand {from_left:.2} from the left edge and {from_right:.2} from the right, and the one row has both 12 (A933e: the `+` on the axis of the words; A1037g: its mirror)"));
    }
}

/// The four round buttons are one disc of 24, in the one row at rest (the microphone in Send's place), with words written (Send) and while the agent works (Stop), and the one row has the `+` and the
/// last disc 12 from the card's two edges as it had 12.6; the stacked card keeps the 8 that its two boxes stand in from its edges, and its discs, which fill their boxes now, stand there too.
#[gpui_kit::test]
fn the_four_round_buttons_are_one_disc_of_24_and_the_one_row_has_them_12_from_the_card_and_the_stacked_card_8(cx: &mut TestAppContext) {
    let (_guard, handle, terminal, view) = chat_window(cx, true, his_thread());
    let mut faults = Vec::new();
    cx.update_window(handle, |_, window, cx| {
        for width in [900.0f32, 300.0] {
            drawn_in(window, cx, width);
            let boxes = drawn_with(&view, "", window, cx);
            the_discs(&boxes, "chat-voice", &format!("at rest, {width} points"), &mut faults);
            let boxes = drawn_with(&view, "hello", window, cx);
            the_discs(&boxes, "chat-send", &format!("with words written, {width} points"), &mut faults);
        }
        // The stacked card: the `+` and Send are their boxes' 24 and stand 8 in from the card's edges, the disc and the box one.
        drawn_in(window, cx, 900.0);
        let boxes = drawn_with(&view, "one\ntwo", window, cx);
        let field = boxes["chat-field"];
        for (name, disc) in [("the `+`", "chat-attach-circle"), ("Send", "chat-send-circle")] {
            let Some(&disc) = boxes.get(disc) else {
                faults.push(format!("stacked: the disc of {name} is not drawn: {:?}", names_with(&boxes, "chat-")));
                continue;
            };
            if (disc.2 - 24.0).abs() > PIXEL {
                faults.push(format!("stacked: the disc of {name} is {} across and not 24", disc.2));
            }
            let from = if name == "Send" { field.0 + field.2 - (disc.0 + disc.2) } else { disc.0 - field.0 };
            if (from - 8.0).abs() > PIXEL {
                faults.push(format!("stacked: the disc of {name} stands {from:.2} in from the card's edge and the stacked card has 8"));
            }
        }
        drawn_with(&view, "", window, cx);
    })
    .unwrap();
    // The agent works and nothing is written: Stop is the same disc, in Send's place.
    cx.update_window(handle, |_, _, cx| {
        terminal.update(cx, |terminal, cx| terminal.hears(&[Event::User { text: "go on".into(), queued: false, files: Vec::new() }, Event::Working { doing: Some("thinking".into()), secs: 0 }], cx));
        view.update(cx, |view, cx| view.sync(cx));
    })
    .unwrap();
    cx.update_window(handle, |_, window, cx| {
        for width in [900.0f32, 300.0] {
            drawn_in(window, cx, width);
            let boxes = drawn_with(&view, "", window, cx);
            the_discs(&boxes, "chat-stop", &format!("at work, {width} points"), &mut faults);
        }
    })
    .unwrap();
    assert!(faults.is_empty(), "the round buttons of the row are not what they are said to be:\n{}", faults.join("\n"));
}

// ==== item 4: the room over the first line ====

/// The room over the first line of the stacked card is the 8 that it has under the last, where it was 12: the stacked card of one line is 72 and of two lines 96.
#[test]
fn the_room_over_the_first_line_is_8_so_the_stacked_card_of_one_line_is_72_and_of_two_96() {
    assert_eq!(field::TOP, 8.0, "the room over the first line is the same 8 as under the last");
    assert_eq!(field::LINE, 24.0, "a line of the field is 24");
    assert_eq!((field::height(1, 1, field::LINE), field::height(2, 1, field::LINE)), (72.0, 96.0), "the stacked card with one line of text and with two");
}

/// The first line of the stacked card stands 8 under its top, and the card of two lines is 96 high.
#[gpui_kit::test]
fn the_first_line_of_the_stacked_card_stands_8_under_its_top_and_two_lines_make_it_96(cx: &mut TestAppContext) {
    let (_guard, handle, _terminal, view) = chat_window(cx, true, his_thread());
    cx.update_window(handle, |_, window, cx| {
        for width in [900.0f32, 420.0] {
            drawn_in(window, cx, width);
            let boxes = drawn_with(&view, "one\ntwo", window, cx);
            let (field, input) = (boxes["chat-field"], boxes["chat-input"]);
            assert!((field.3 - 96.0).abs() <= 0.5, "two lines make the stacked card 96 high at {width} points: {field:?}");
            assert!((input.1 - field.1 - 8.0).abs() <= 0.5, "the first line stands {} under the card's top at {width} points, and the room over it is 8: {input:?} {field:?}", input.1 - field.1);
        }
    })
    .unwrap();
}

