//! The strip at the LEFT edge of a Thread (way A of `design12_message_rail_left`, built by `build13_message_rail_left`, moved into the margin by b4725), in a real window of GPUI's test
//! context: where its frame stands in a wide and a roomy pane, that its card comes at its right and is inside the pane, where the words begin and end (the strip takes no room from
//! them, and nothing is given up at the right), where the wash of a press lies, and that Dark and Light draw it in the same place. Where it is drawn at all is `strip_narrow.rs`;
//! the strip in a split's second pane and beside a file is `workspace/card/preview/strip_beside_tests.rs`.

use super::strip_narrow::{Boxes, Square, boxes, dashes_in, extent, settle, size_to, turns};
use super::*;
use crate::chat_ui::history_rail::{AIR, CARD_W, FRAME, INSET, MARGIN_LEAST, room_beside};
use std::time::Duration;

fn move_to(window: &mut Window, cx: &mut App, x: f32, y: f32) {
    let event = gpui_kit::MouseMoveEvent { position: gpui_kit::point(px(x), px(y)), pressed_button: None, modifiers: gpui_kit::Modifiers::none() };
    window.dispatch_event(gpui_kit::PlatformInput::MouseMove(event), cx);
}

/// A press and a let-go at a point of the window, by the real input path (the pointer comes there first, as a hand's does).
fn press_at(window: &mut Window, cx: &mut App, x: f32, y: f32) {
    move_to(window, cx, x, y);
    let position = gpui_kit::point(px(x), px(y));
    let down = gpui_kit::MouseDownEvent { button: gpui_kit::MouseButton::Left, position, modifiers: gpui_kit::Modifiers::none(), click_count: 1, first_mouse: false };
    window.dispatch_event(gpui_kit::PlatformInput::MouseDown(down), cx);
    let up = gpui_kit::MouseUpEvent { button: gpui_kit::MouseButton::Left, position, modifiers: gpui_kit::Modifiers::none(), click_count: 1 };
    window.dispatch_event(gpui_kit::PlatformInput::MouseUp(up), cx);
}

/// The strip's frame as drawn, which has to be there.
fn frame_of(drawn: &Boxes, width: f32) -> Square {
    *drawn.get("history-rail").unwrap_or_else(|| panic!("the strip is there at {width}: {:?}", drawn.keys().filter(|name| name.starts_with("history")).collect::<Vec<_>>()))
}

/// The pointer comes onto the middle of the frame and the window settles, the ticks having glided to their lengths and the card come in: the
/// frame, and what is drawn then.
fn point_on_the_strip(cx: &mut TestAppContext, handle: AnyWindowHandle) -> (Square, Boxes) {
    let frame = frame_of(&boxes(cx, handle), 0.0);
    cx.update_window(handle, |_, window, cx| move_to(window, cx, frame.0 + frame.2 / 2.0, frame.1 + frame.3 / 2.0)).unwrap();
    settle(cx, handle);
    crate::widgets::advance_clock(Duration::from_millis(250));
    settle(cx, handle);
    (frame, boxes(cx, handle))
}

/// The pointer goes to the words, half way between the card's end and the pane's edge: the card is gone in the frame that it leaves.
fn leave_the_strip(cx: &mut TestAppContext, handle: AnyWindowHandle, width: f32) {
    cx.update_window(handle, |_, window, cx| move_to(window, cx, (INSET + FRAME + 8.0 + CARD_W + width) / 2.0, 20.0)).unwrap();
    settle(cx, handle);
    assert!(!boxes(cx, handle).contains_key("history-card"), "the pointer has left and the card has gone");
}

#[gpui_kit::test]
fn the_strip_stands_8_points_in_from_the_left_edge_in_a_wide_and_in_a_roomy_pane_and_in_the_narrowest_that_holds_it(cx: &mut TestAppContext) {
    let (_guard, handle, _terminal, _view) = chat_window(cx, true, turns(6, 5));
    // 1800 and 1280 are wide (the column is in the middle and the strip is in the margin), 940 is roomy, and the last is the narrowest pane whose margin holds the strip.
    for width in [1800.0_f32, 1280.0, 940.0, COLUMN + 2.0 * MARGIN_LEAST] {
        size_to(cx, handle, width, 700.0);
        let drawn = boxes(cx, handle);
        let frame = frame_of(&drawn, width);
        assert!((frame.0 - INSET).abs() <= 0.5, "at {width} the frame begins {INSET} points from the pane's left edge: {frame:?}");
        assert_eq!(frame.2, FRAME, "at {width} it is {FRAME} points wide");
        assert_eq!(dashes_in(&drawn), 6, "at {width}: one tick for each message of his");
        // With no card up the strip is the frame and its ticks, and none of them is anywhere but at the left.
        for (name, square) in drawn.iter().filter(|(name, _)| name.starts_with("history-rail") || name.starts_with("history-tick")) {
            assert!(square.0 >= INSET - 0.5 && square.0 + square.2 <= INSET + FRAME + 0.5, "at {width} {name} is {square:?}: inside the frame, at the left");
        }
    }
}

#[gpui_kit::test]
fn the_card_comes_at_the_right_of_the_strip_and_is_inside_the_pane(cx: &mut TestAppContext) {
    let (_guard, handle, _terminal, _view) = chat_window(cx, true, turns(6, 5));
    for width in [1280.0_f32, 940.0, COLUMN + 2.0 * MARGIN_LEAST] {
        size_to(cx, handle, width, 800.0);
        let (frame, open) = point_on_the_strip(cx, handle);
        let card = *open.get("history-card").unwrap_or_else(|| panic!("a pointer on the strip brings the card at {width}: {:?}", open.keys().collect::<Vec<_>>()));
        assert_eq!(card.2, CARD_W, "at {width} the card is {CARD_W} points wide");
        assert!((card.0 - (frame.0 + frame.2) - 8.0).abs() <= 0.5, "at {width} it begins 8 points to the right of the frame: {card:?} {frame:?}");
        assert!(card.0 + card.2 <= width, "at {width} it is inside the pane: {card:?}");
        assert!((card.0 + card.2 - (INSET + FRAME + 8.0 + CARD_W)).abs() <= 0.5, "at {width} it ends 344 points from the left edge, wherever the right edge is: {card:?}");
        leave_the_strip(cx, handle, width);
    }
}

#[gpui_kit::test]
fn the_words_have_the_same_two_edges_with_the_strip_and_without_it_at_every_width_across_the_least_that_holds_it(cx: &mut TestAppContext) {
    let (_guard, handle, _terminal, _view) = chat_window(cx, true, turns(6, 5));
    // From 860 to 900 the margin crosses what the strip asks for: the strip comes in the margin at one of these, and the column does not move for it.
    for width in [860.0_f32, 870.0, 883.0, 884.0, 885.0, 900.0, 940.0, 1280.0, 1800.0] {
        size_to(cx, handle, width, 700.0);
        let drawn = boxes(cx, handle);
        assert_eq!(drawn.contains_key("history-rail"), room_beside(width) >= MARGIN_LEAST, "at {width} the strip is drawn where the margin holds it and only there");
        let (left, right) = extent(&drawn);
        assert!((left - (width - COLUMN) / 2.0).abs() <= 0.5 && (right - left - COLUMN).abs() <= 0.5, "at {width} the column is in the middle: {left} to {right}");
    }
}

#[gpui_kit::test]
fn the_right_edge_gives_up_nothing_to_the_strip_it_is_the_scroll_bars(cx: &mut TestAppContext) {
    let (_guard, handle, _terminal, _view) = chat_window(cx, true, turns(6, 5));
    // Where the words are the whole row they end at the margin of the rows, 16 points short of the pane's edge, as they do in a pane that has no strip at all: the strip took no room at
    // that side. Where the strip is drawn it is in the margin at the left, and nothing of it is in the 16 points of the scroll bar's track at the right.
    for width in [400.0_f32, 540.0, 688.0, 766.0, 800.0] {
        size_to(cx, handle, width, 700.0);
        let drawn = boxes(cx, handle);
        let (_, right) = extent(&drawn);
        assert!((right - (width - S4)).abs() <= 0.5, "at {width} the words end at the right margin: {right}");
        assert!(!drawn.contains_key("history-rail"), "at {width} the margin has no room for the strip");
    }
    for width in [COLUMN + 2.0 * MARGIN_LEAST, 940.0, 1280.0] {
        size_to(cx, handle, width, 700.0);
        let drawn = boxes(cx, handle);
        let frame = frame_of(&drawn, width);
        assert!(frame.0 + frame.2 <= width - 16.0, "at {width} nothing of the strip is in the 16 points of the scroll bar's track: {frame:?}");
    }
}

#[gpui_kit::test]
fn the_wash_of_a_press_lies_over_the_column_in_a_roomy_pane_and_in_a_wide_one(cx: &mut TestAppContext) {
    // The wash lives 700 ms of the motion clock (`history_rail::FLASH`). On the wall's clock a frame that is slow under load (the press, a
    // frame, `run_until_parked`, the two frames of `boxes`) could take those 700 ms, and the wash was gone before the box was read: the
    // clock is pinned and moves only by the `advance_clock` below, which is also what lets it go.
    let _clock = crate::widgets::step_clock_in_test();
    let (_guard, handle, _terminal, _view) = chat_window(cx, true, turns(6, 1));
    for width in [1280.0_f32, 940.0, COLUMN + 2.0 * MARGIN_LEAST] {
        size_to(cx, handle, width, 560.0);
        let drawn = boxes(cx, handle);
        let dash = *drawn.get("history-tick-5").unwrap_or_else(|| panic!("the strip has its last tick at {width}: {:?}", drawn.keys().collect::<Vec<_>>()));
        cx.update_window(handle, |_, window, cx| press_at(window, cx, dash.0 + dash.2 / 2.0, dash.1 + dash.3 / 2.0)).unwrap();
        cx.update_window(handle, |_, window, cx| window.render_frame(cx)).unwrap();
        cx.run_until_parked();
        let after = boxes(cx, handle);
        let flash = *after.get("history-rail-flash").unwrap_or_else(|| panic!("the row of the message that was pressed flashes at {width}: {:?}", after.keys().collect::<Vec<_>>()));
        let (left, right) = extent(&after);
        assert!((flash.0 - left).abs() <= 0.5, "at {width} the wash begins where the words begin: {flash:?} and {left}");
        assert!((flash.0 + flash.2 - right).abs() <= 0.5, "at {width} it ends where they end: {flash:?} and {right}");
        // Let it go before the next width.
        crate::widgets::advance_clock(Duration::from_millis(1500));
        settle(cx, handle);
    }
}

#[gpui_kit::test]
fn dark_and_light_draw_the_strip_and_its_card_in_the_same_place(cx: &mut TestAppContext) {
    let (_guard, handle, _terminal, view) = chat_window(cx, true, turns(6, 5));
    size_to(cx, handle, 940.0, 800.0);
    let mut seen = Vec::new();
    for appearance in [Appearance::Dark, Appearance::Light] {
        cx.update(|cx| view.update(cx, |view, cx| view.set_theme(Theme::new(appearance), cx)));
        settle(cx, handle);
        let (frame, open) = point_on_the_strip(cx, handle);
        let card = open.get("history-card").copied();
        assert!(card.is_some(), "{appearance:?}: the pointer on the strip brings the card");
        seen.push((frame, card, extent(&open), dashes_in(&open)));
        leave_the_strip(cx, handle, 940.0);
    }
    assert_eq!(seen[0], seen[1], "the strip, its card and the words are where they are in Dark and in Light");
    assert!((seen[1].0.0 - INSET).abs() <= 0.5 && seen[1].2.0 >= INSET + FRAME + AIR - 0.5, "and where the left edge puts them: {:?}", seen[1]);
}
