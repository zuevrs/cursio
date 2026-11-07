//! The strip at the LEFT edge of a Thread (way A of `design12_message_rail_left`, built by `build13_message_rail_left`), in a real window of
//! GPUI's test context: where its frame stands in a wide, a roomy and a narrow pane, that its card comes at its right and is inside the pane
//! at 400, where the words begin and end (the left gives up the gutter and the right gives up nothing), the room that the study measured in
//! five panes, where the wash of a press lies, and that Dark and Light draw it in the same place. The numbers by themselves are
//! `tests/strip_left.rs`; the strip in a split's second pane and beside a file is `workspace/card/preview/strip_beside_tests.rs`.

use super::strip_narrow::{Boxes, Square, boxes, dashes_in, extent, settle, size_to, turns};
use super::*;
use crate::chat_ui::history_rail::{CARD_W, FRAME, INSET, REACH};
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
fn the_strip_stands_8_points_in_from_the_left_edge_in_a_wide_a_roomy_and_a_narrow_pane(cx: &mut TestAppContext) {
    let (_guard, handle, _terminal, _view) = chat_window(cx, true, turns(6, 5));
    // 1800 and 1280 are wide (the column is in the middle and the strip is in the margin), 940 is roomy (the column is whole and has the
    // strip's reach free), 688 is a window of 990 with Sessions open and 400 is the narrowest pane that has a strip.
    for width in [1800.0_f32, 1280.0, 940.0, 688.0, 400.0] {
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
fn the_card_comes_at_the_right_of_the_strip_and_is_inside_the_pane_even_at_400(cx: &mut TestAppContext) {
    let (_guard, handle, _terminal, _view) = chat_window(cx, true, turns(6, 5));
    for width in [1280.0_f32, 688.0, 400.0] {
        size_to(cx, handle, width, 800.0);
        let (frame, open) = point_on_the_strip(cx, handle);
        let card = *open.get("history-card").unwrap_or_else(|| panic!("a pointer on the strip brings the card at {width}: {:?}", open.keys().collect::<Vec<_>>()));
        assert_eq!(card.2, CARD_W, "at {width} the card is {CARD_W} points wide");
        assert!((card.0 - (frame.0 + frame.2) - 8.0).abs() <= 0.5, "at {width} it begins 8 points to the right of the frame: {card:?} {frame:?}");
        assert!(card.0 + card.2 <= width, "at {width} it is inside the pane: {card:?}");
        assert!((card.0 + card.2 - (INSET + FRAME + 8.0 + CARD_W)).abs() <= 0.5, "at {width} it ends 344 points from the left edge, wherever the right edge is: {card:?}");
        leave_the_strip(cx, handle, width);
    }
    // And at 400 it is over the starts of the lines, which begin at the strip's reach, 40, and does not touch the scroll bar's 16 at the right.
    size_to(cx, handle, 400.0, 800.0);
    let (_, open) = point_on_the_strip(cx, handle);
    let (left, _) = extent(&open);
    assert!(open["history-card"].0 >= left - 4.0, "it is over the lines, not before them: {:?} and the words begin at {left}", open["history-card"]);
    assert!(open["history-card"].0 + CARD_W <= 400.0 - 16.0, "and it leaves the scroll bar's track alone");
}

#[gpui_kit::test]
fn the_words_begin_at_the_strips_reach_from_400_to_860_and_the_column_is_in_the_middle_after_it(cx: &mut TestAppContext) {
    let (_guard, handle, _terminal, _view) = chat_window(cx, true, turns(6, 5));
    for width in [400.0_f32, 540.0, 688.0, 766.0, 836.0, 840.0, 850.0, 859.0, 860.0] {
        size_to(cx, handle, width, 700.0);
        let (left, _) = extent(&boxes(cx, handle));
        assert!((left - REACH).abs() <= 0.5, "at {width} the words begin at the strip's reach, {REACH}: {left}");
    }
    for width in [861.0_f32, 940.0, 1280.0, 1800.0] {
        size_to(cx, handle, width, 700.0);
        let (left, right) = extent(&boxes(cx, handle));
        assert!((left - (width - COLUMN) / 2.0).abs() <= 0.5 && (right - left - COLUMN).abs() <= 0.5, "at {width} the column is in the middle: {left} to {right}");
    }
}

#[gpui_kit::test]
fn the_right_edge_gives_up_nothing_to_the_strip_it_is_the_scroll_bars(cx: &mut TestAppContext) {
    let (_guard, handle, _terminal, _view) = chat_window(cx, true, turns(6, 5));
    // Where the words are the whole row (836 and under) they end at the margin of the rows, 16 points short of the pane's edge, as they do
    // in a pane that has no strip at all (380 has none): the strip took no room at that side.
    for width in [400.0_f32, 540.0, 688.0, 766.0, 836.0] {
        size_to(cx, handle, width, 700.0);
        let drawn = boxes(cx, handle);
        let (_, right) = extent(&drawn);
        assert!((right - (width - S4)).abs() <= 0.5, "at {width} the words end at the right margin: {right}");
        let frame = frame_of(&drawn, width);
        assert!(frame.0 + frame.2 <= width - 16.0, "at {width} nothing of the strip is in the 16 points of the scroll bar's track: {frame:?}");
    }
    size_to(cx, handle, 380.0, 700.0);
    let (_, bare) = extent(&boxes(cx, handle));
    assert!((bare - (380.0 - S4)).abs() <= 0.5, "380 has no strip: its words end at the same margin: {bare}");
}

#[gpui_kit::test]
fn the_words_keep_the_room_that_the_study_measured_in_the_five_panes(cx: &mut TestAppContext) {
    let (_guard, handle, _terminal, _view) = chat_window(cx, true, turns(6, 5));
    // The pane's width and the width of the words in it: a window of 1440 and one of 990 with its docks shut, one of 990 with Sessions open,
    // one of 750, and the narrowest pane that has a strip.
    for (pane, kept) in [(1390.0_f32, 780.0_f32), (940.0, 780.0), (688.0, 632.0), (700.0, 644.0), (400.0, 344.0)] {
        size_to(cx, handle, pane, 700.0);
        let (left, right) = extent(&boxes(cx, handle));
        assert!((right - left - kept).abs() <= 0.5, "a pane of {pane}: the words are {} wide and should be {kept}", right - left);
    }
}

#[gpui_kit::test]
fn the_wash_of_a_press_lies_over_the_column_in_a_narrow_pane_and_in_a_wide_one(cx: &mut TestAppContext) {
    // The wash lives 700 ms of the motion clock (`history_rail::FLASH`). On the wall's clock a frame that is slow under load (the press, a
    // frame, `run_until_parked`, the two frames of `boxes`) could take those 700 ms, and the wash was gone before the box was read: the
    // clock is pinned and moves only by the `advance_clock` below, which is also what lets it go.
    let _clock = crate::widgets::step_clock_in_test();
    let (_guard, handle, _terminal, _view) = chat_window(cx, true, turns(6, 1));
    for width in [1280.0_f32, 850.0, 678.0] {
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
    size_to(cx, handle, 688.0, 800.0);
    let mut seen = Vec::new();
    for appearance in [Appearance::Dark, Appearance::Light] {
        cx.update(|cx| view.update(cx, |view, cx| view.set_theme(Theme::new(appearance), cx)));
        settle(cx, handle);
        let (frame, open) = point_on_the_strip(cx, handle);
        let card = open.get("history-card").copied();
        assert!(card.is_some(), "{appearance:?}: the pointer on the strip brings the card");
        seen.push((frame, card, extent(&open), dashes_in(&open)));
        leave_the_strip(cx, handle, 688.0);
    }
    assert_eq!(seen[0], seen[1], "the strip, its card and the words are where they are in Dark and in Light");
    assert!((seen[1].0.0 - INSET).abs() <= 0.5 && seen[1].2.0 >= REACH - 0.5, "and where the left edge puts them: {:?}", seen[1]);
}
