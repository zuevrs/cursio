//! The strip of tabs asks for a few frames in a row and no more (fix139, b415; the limit is `strip_passes.rs`).
//!
//! `Render for Workspace` asks for one more frame when the strip's room, its count of items or its "can be moved" is not what the frame before
//! saw, until the layout and the room agree. Before this the asks had no end: a layout that never agrees drew the window at every frame for
//! ever, and a stepped clock that ran such a window never returned (b382, fix131 r4). The first test makes a layout that never agrees (the room
//! moves by forty points in every other frame: a test's seam, `Passes::wobble`) and counts what the strip does. Without the limit it ends in a
//! red that says the window did not come to rest, after the 2,000 tasks or the 20 s that `park` gives one step; with it, in `AT_MOST` asks. The second
//! test is the other side, so that the limit is not a way to hide a layout that takes long: the window that took the most passes of any seen
//! (seven tabs at 125 per cent, five pinned, at every width from a narrow strip to a wide one, each reached by a jump) never comes near it.

use super::fuzz_found_tests::{a_window_of_tabs, strip_reports};
use super::rest_asks_window_tests::park;
use super::strip_passes::AT_MOST;
use super::*;
use gpui_kit::TestAppContext;
use gpui_kit::test::TestWindowExt as _;

/// What the strip has done so far: the asks made in all, the asks in a row now, the longest run, and the frames let go at the limit.
fn counts(cx: &mut TestAppContext, view: &Entity<Workspace>) -> (u32, u8, u8, u32) {
    view.read_with(cx, |ws, _| (ws.strip_pass.asked(), ws.strip_pass.in_a_row(), ws.strip_pass.longest(), ws.strip_pass.gave_up()))
}

/// One frame, and every task it made (each draw that a task asks for is one of them), as far as `park` lets a step go.
fn a_frame_and_what_it_asks(cx: &mut TestAppContext, handle: gpui_kit::AnyWindowHandle) {
    cx.update_window(handle, |_, window, cx| window.render_frame(cx)).expect("the window is open");
    park(cx).unwrap_or_else(|why| panic!("the strip's layout moved at every frame and the window never came to rest: {why}"));
}

#[gpui_kit::test]
fn a_layout_that_never_settles_stops_asking_at_the_limit_says_so_and_counts_again_from_the_next_frame_that_agrees(cx: &mut TestAppContext) {
    let (guard, handle, view) = a_window_of_tabs(cx, 3, 0, 100);
    for _ in 0..8 {
        a_frame_and_what_it_asks(cx, handle);
    }
    let (asked, in_a_row, _, gave_up) = counts(cx, &view);
    assert_eq!((in_a_row, gave_up), (0, 0), "a window that has come up has settled, and has asked for nothing at the limit");

    // The room that the strip judges by moves by forty points in every other frame: whatever it is given, the layout does not agree with it.
    view.update(cx, |ws, _| ws.strip_pass.wobble_by(40.0));
    a_frame_and_what_it_asks(cx, handle);
    let (asked_then, in_a_row, longest, gave_up) = counts(cx, &view);
    assert_eq!(asked_then - asked, u32::from(AT_MOST), "a layout that never settles is asked for {AT_MOST} frames and no more");
    assert_eq!((in_a_row, longest), (AT_MOST, AT_MOST), "the run is at the limit");
    assert!(gave_up >= 1, "the frame that was let go at the limit is counted ({gave_up})");
    assert_eq!(park(cx), Ok(0), "nothing is left to run: the window is at rest, though its layout is not");

    // The person's own frames go on being drawn, and the layout that does not agree is let go in each of them, with no ask.
    for _ in 0..4 {
        cx.update_window(handle, |_, window, cx| window.render_frame(cx)).expect("the window is open");
    }
    let _ = park(cx);
    let (asked_now, _, _, gave_up_now) = counts(cx, &view);
    assert_eq!(asked_now, asked_then, "no ask was made at the limit");
    assert!(gave_up_now > gave_up, "and each frame that was let go is counted: {gave_up} then, {gave_up_now} now");

    // The layout agrees again: the first frame that finds it as the frame before left it starts the count again.
    view.update(cx, |ws, _| ws.strip_pass.wobble_by(0.0));
    for _ in 0..3 {
        a_frame_and_what_it_asks(cx, handle);
    }
    assert_eq!(counts(cx, &view).1, 0, "a layout that agrees ends the run");
    view.update(cx, |ws, _| ws.strip_pass.wobble_by(40.0));
    let before = counts(cx, &view).0;
    a_frame_and_what_it_asks(cx, handle);
    assert_eq!(counts(cx, &view).0 - before, u32::from(AT_MOST), "and the next layout that never settles is given its {AT_MOST} again");

    cx.update_window(handle, |_, window, _| window.remove_window()).expect("the window is open");
    let _ = park(cx);
    crate::scale::set(crate::config::UiScale(crate::config::UiScale::WHOLE), crate::config::Density::Comfortable);
    drop(guard);
}

#[gpui_kit::test]
fn a_strip_that_settles_never_comes_near_the_limit_at_any_width_that_it_is_given(cx: &mut TestAppContext) {
    let mut most = (0u8, String::new());
    let mut jumps = 0;
    for (count, pinned, percent) in [(7, 5, 125), (2, 0, 100), (15, 2, 200)] {
        let (guard, handle, view) = a_window_of_tabs(cx, count, pinned, percent);
        // Each width is reached by a jump from a strip that had settled at another width, as when a panel opens or closes or a window is
        // zoomed, so that a strip that is in one of its two states is met from the other.
        for from in [320.0_f32, 2400.0] {
            for step in 0..22 {
                let width = 280.0 + 100.0 * step as f32;
                strip_reports(cx, handle, &view, from, 8);
                view.update(cx, |ws, _| ws.strip_pass.forget_longest());
                strip_reports(cx, handle, &view, width, 8);
                jumps += 1;
                let (_, _, longest, gave_up) = counts(cx, &view);
                assert_eq!(gave_up, 0, "{count} tabs, {pinned} pinned, {percent} per cent, from {from} to {width}: the strip was let go at the limit");
                if longest > most.0 {
                    most = (longest, format!("{count} tabs, {pinned} pinned, {percent} per cent, from {from} to {width} points"));
                }
            }
        }
        cx.update_window(handle, |_, window, _| window.remove_window()).expect("the window is open");
        let _ = park(cx);
        crate::scale::set(crate::config::UiScale(crate::config::UiScale::WHOLE), crate::config::Density::Comfortable);
        drop(guard);
    }
    eprintln!("strip passes: over {jumps} jumps the longest run of asks was {} of the {AT_MOST} that are given ({})", most.0, most.1);
    assert!(
        u32::from(most.0) * 3 <= u32::from(AT_MOST),
        "the longest run of asks was {} of the {AT_MOST} that are given, at {}: the limit is meant to be more than three times any layout that settles",
        most.0,
        most.1
    );
}
