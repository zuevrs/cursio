//! A pane that scrolls by the pixel (`[terminal] smooth_scroll`, `overscroll`), in a window of GPUI's test platform: that it is off until
//! it is asked for, what a trackpad and a wheel do to the rows and to the shift, that it settles on a row, that a program's mouse and its
//! own screen keep whole rows, that the pointer finds the cell that is under it when the pane is shifted, and that the window asks for
//! frames only while something moves. The arithmetic itself is pinned in `smooth::tests`.
use super::wheel_window_tests::{Pane, motion, option};
use super::*;
use gpui_kit::test::TestWindowExt as _;
use gpui_kit::{Modifiers, ScrollDelta, TestAppContext};

/// How far the pane is shifted now, in points, as the view last said it.
pub(super) fn shift(cx: &mut TestAppContext, pane: &Pane) -> f32 {
    cx.update(|cx| pane.view.read(cx).shift())
}

/// What the program in the pane is told, as the screen takes it.
fn feed(cx: &mut TestAppContext, pane: &Pane, text: &str) {
    use alacritty_terminal::vte::ansi::{Processor, StdSyncHandler};
    cx.update(|cx| {
        pane.terminal.update(cx, |terminal, _| {
            let mut parser = Processor::<StdSyncHandler>::new();
            parser.advance(&mut *terminal.term.lock(), text.as_bytes());
        });
    });
    pane.draw(cx);
}

/// A trackpad that moves by this many points.
pub(super) fn points(cx: &mut TestAppContext, pane: &Pane, by: f32) {
    pane.wheel(cx, ScrollDelta::Pixels(point(px(0.0), px(by))), Modifiers::none());
}

/// Frames for `ms` of the window's clock, a sixtieth of a second apart: what a display that is looked at does.
pub(super) fn frames(cx: &mut TestAppContext, pane: &Pane, ms: u64) {
    let mut left = ms as i64;
    while left > 0 {
        pane.wait(cx, Duration::from_micros(16_667));
        pane.draw(cx);
        left -= 17;
    }
}

/// The history that a pane has above what it shows, to scroll to the top of.
pub(super) fn history(cx: &mut TestAppContext, pane: &Pane) -> usize {
    cx.update(|cx| pane.terminal.read(cx).term.lock().grid().history_size())
}

/// A pane with `smooth_scroll` on, the system wanting motion, and the window's lock held: the flag for motion is the process's. A test
/// of another window may turn it while this one is at it, so a test that finds it so tries again a moment later.
fn smooth_pane(cx: &mut TestAppContext, id: u32, overscroll: bool) -> Option<Pane> {
    let pane = Pane::open(cx, id);
    pane.set(cx, 1.0, true);
    cx.update(|cx| pane.view.update(cx, |view, _| view.set_scrolling(1.0, true, overscroll)));
    if motion(cx, true) {
        Some(pane)
    } else {
        std::thread::sleep(Duration::from_millis(25));
        None
    }
}

/// Runs a test of a pane that moves by the pixel, again with another pane when the system's motion was turned off by another test.
pub(super) fn with_smooth_pane(cx: &mut TestAppContext, first_id: u32, overscroll: bool, test: impl Fn(&mut TestAppContext, &Pane)) {
    let _guard = crate::probe::lock_window();
    // The motion clock goes on only by what the test says, so that a slow frame is not a pause of the hand.
    let _clock = crate::widgets::step_clock_in_test();
    for attempt in 0..40 {
        if let Some(pane) = smooth_pane(cx, first_id + attempt, overscroll) {
            test(cx, &pane);
            return;
        }
    }
    panic!("the system's motion would not stay on for this test");
}

#[gpui_kit::test]
fn a_pane_scrolls_by_whole_rows_and_is_never_shifted_until_smooth_scrolling_is_asked_for(cx: &mut TestAppContext) {
    let pane = Pane::open(cx, 1001);
    assert!(!cx.update(|cx| pane.view.read(cx).smooth_scroll), "the default is today's");
    let row = pane.row(cx);
    // A trackpad that moves half a row waits for the other half, as it always did: nothing is drawn between two rows.
    points(cx, &pane, row / 2.0);
    assert_eq!((pane.up(cx), shift(cx, &pane)), (0, 0.0));
    points(cx, &pane, row / 2.0);
    assert_eq!((pane.up(cx), shift(cx, &pane)), (1, 0.0));
    pane.notches(cx, 3.0, Modifiers::none());
    assert_eq!((pane.up(cx), shift(cx, &pane)), (4, 0.0));
    assert!(!cx.update(|cx| pane.view.read(cx).smooth.active()), "and nothing asks for frames");
    assert_eq!(cx.update(|cx| pane.view.read(cx).geometry.shift), 0.0);
}

#[gpui_kit::test]
fn a_trackpad_moves_the_pane_by_the_point_and_the_grid_by_whole_rows(cx: &mut TestAppContext) {
    with_smooth_pane(cx, 1010, false, |cx, pane| {
        let row = pane.row(cx);
        points(cx, pane, 5.0);
        assert_eq!(pane.up(cx), 0, "five points are not a row");
        assert!((shift(cx, pane) - 5.0).abs() < 1e-3, "{}", shift(cx, pane));
        pane.draw(cx);
        assert!((cx.update(|cx| pane.view.read(cx).geometry.shift) - 5.0).abs() < 1e-3, "the element drew the rows that much lower");
        points(cx, pane, row);
        assert_eq!(pane.up(cx), 1, "a row and five points: one row for the grid");
        assert!((shift(cx, pane) - 5.0).abs() < 1e-3, "and the five are still the shift");
        // The other way, past the row line: the row goes back to the grid, and what is left of it is the shift.
        points(cx, pane, -7.0);
        assert_eq!(pane.up(cx), 0);
        assert!((shift(cx, pane) - (row - 2.0)).abs() < 1e-3, "{}", shift(cx, pane));
    });
}

#[gpui_kit::test]
fn the_fingers_that_stop_leave_the_pane_on_the_nearest_row_within_150_ms(cx: &mut TestAppContext) {
    with_smooth_pane(cx, 1060, false, |cx, pane| {
        let row = pane.row(cx);
        for (by, rows) in [(0.3, 0), (0.8, 1)] {
            let was = pane.up(cx);
            points(cx, pane, by * row);
            assert!(shift(cx, pane) > 0.0);
            // The last event, and then a display's frames: 150 ms, and the frame that finds it so.
            frames(cx, pane, 150 + 17);
            assert_eq!(shift(cx, pane), 0.0, "at rest on a row after {by} of a row");
            assert_eq!(pane.up(cx), was + rows);
            assert!(!cx.update(|cx| pane.view.read(cx).smooth.active()));
        }
    });
}

#[gpui_kit::test]
fn the_pane_never_jumps_while_it_settles(cx: &mut TestAppContext) {
    with_smooth_pane(cx, 1070, false, |cx, pane| {
        let row = pane.row(cx);
        points(cx, pane, 0.7 * row);
        let at = |cx: &mut TestAppContext| pane.up(cx) as f32 * row + shift(cx, pane);
        let mut before = at(cx);
        for _ in 0..14 {
            frames(cx, pane, 17);
            let now = at(cx);
            assert!((now - before).abs() < row / 2.0, "a frame moved the content from {before} to {now}");
            before = now;
        }
    });
}

#[gpui_kit::test]
fn the_steps_of_a_wheel_glide_and_option_goes_five_times_as_far(cx: &mut TestAppContext) {
    with_smooth_pane(cx, 1020, false, |cx, pane| {
        pane.notches(cx, 1.0, option());
        let mut seen = vec![pane.up(cx)];
        for _ in 0..40 {
            frames(cx, pane, 17);
            seen.push(pane.up(cx));
        }
        assert_eq!(pane.up(cx), 5, "five rows for a notch: {seen:?}");
        assert_eq!(shift(cx, pane), 0.0);
        pane.set(cx, 2.0, true);
        pane.notches(cx, -1.0, Modifiers::none());
        frames(cx, pane, 600);
        assert_eq!(pane.up(cx), 3, "two rows back at a speed of two");
    });
}

#[gpui_kit::test]
fn a_speed_under_one_takes_several_notches_for_a_row_as_it_does_for_whole_rows(cx: &mut TestAppContext) {
    with_smooth_pane(cx, 1030, false, |cx, pane| {
        pane.set(cx, 0.5, true);
        pane.notches(cx, 1.0, Modifiers::none());
        frames(cx, pane, 300);
        assert_eq!((pane.up(cx), shift(cx, pane)), (0, 0.0), "half a row waits for the other half and is not drawn");
        pane.notches(cx, 1.0, Modifiers::none());
        frames(cx, pane, 300);
        assert_eq!((pane.up(cx), shift(cx, pane)), (1, 0.0));
    });
}

#[gpui_kit::test]
fn a_program_that_has_the_mouse_is_told_of_the_wheel_and_the_pane_stays_on_its_rows(cx: &mut TestAppContext) {
    with_smooth_pane(cx, 1040, false, |cx, pane| {
        feed(cx, pane, "\x1b[?1000h");
        let row = pane.row(cx);
        points(cx, pane, 0.5 * row);
        points(cx, pane, 3.0 * row);
        assert_eq!((pane.up(cx), shift(cx, pane)), (0, 0.0), "the program scrolls itself, if it does");
        // Option goes to it as the modifier it is: the pane does not go five times as far, it does not move at all.
        pane.notches(cx, 2.0, option());
        assert_eq!((pane.up(cx), shift(cx, pane)), (0, 0.0), "Option is the program's while it has the mouse");
        // Shift is what takes the wheel from a program (as it takes the selection): the pane moves, and Option makes it five times as far.
        let shifted = Modifiers { shift: true, alt: true, ..Modifiers::none() };
        pane.notches(cx, 1.0, shifted);
        frames(cx, pane, 600);
        assert_eq!(pane.up(cx), 5, "Shift gives the wheel back to the pane, and Option with it");
        feed(cx, pane, "\x1b[?1000l");
    });
}

#[gpui_kit::test]
fn a_program_with_a_screen_of_its_own_gets_the_wheel_as_arrows_and_is_never_shifted(cx: &mut TestAppContext) {
    with_smooth_pane(cx, 1050, true, |cx, pane| {
        feed(cx, pane, "\x1b[?1049h");
        let row = pane.row(cx);
        for by in [4.0, 40.0, -40.0, 4.0 * row] {
            points(cx, pane, by);
            assert_eq!((pane.up(cx), shift(cx, pane)), (0, 0.0), "{by} points over a screen of the program's own");
        }
        assert!(!cx.update(|cx| pane.view.read(cx).smooth.active()), "not even a pull");
        feed(cx, pane, "\x1b[?1049l");
    });
}

#[gpui_kit::test]
fn a_pane_pulled_past_the_top_gives_a_little_and_springs_back_and_one_that_is_not_asked_to_does_not(cx: &mut TestAppContext) {
    with_smooth_pane(cx, 1080, true, |cx, pane| {
        let row = pane.row(cx);
        let top = history(cx, pane);
        assert!(top > 20, "the pane has a history ({top})");
        // To the top of it, by whole rows, and then pushed on.
        points(cx, pane, top as f32 * row + 5.0 * row);
        frames(cx, pane, 400);
        assert_eq!((pane.up(cx), shift(cx, pane)), (top, 0.0), "at the top, at rest");
        let mut most = 0.0f32;
        for _ in 0..40 {
            points(cx, pane, 9.0);
            most = most.max(shift(cx, pane));
            assert!(shift(cx, pane) <= 24.0 + 1e-3, "{}", shift(cx, pane));
        }
        assert!(most > 10.0, "the pane gave: {most}");
        assert_eq!(pane.up(cx), top, "and no row came in");
        // The fingers lift: it is back in 250 ms, and the last frame of that is the one that finds it so.
        frames(cx, pane, 250 + 17);
        assert_eq!(shift(cx, pane), 0.0);
        // Nothing of this, with the switch off.
        cx.update(|cx| pane.view.update(cx, |view, _| view.set_scrolling(1.0, true, false)));
        for _ in 0..10 {
            points(cx, pane, 9.0);
        }
        assert_eq!(shift(cx, pane), 0.0, "overscroll is off");
    });
}

#[gpui_kit::test]
fn a_pane_pulled_past_the_live_screen_goes_up_and_comes_back(cx: &mut TestAppContext) {
    with_smooth_pane(cx, 1090, true, |cx, pane| {
        for _ in 0..8 {
            points(cx, pane, -10.0);
        }
        assert!(shift(cx, pane) < -5.0, "the rows went up: {}", shift(cx, pane));
        assert_eq!(pane.up(cx), 0);
        pane.draw(cx);
        assert!(cx.update(|cx| pane.view.read(cx).geometry.shift) < -5.0);
        frames(cx, pane, 250 + 17);
        assert_eq!(shift(cx, pane), 0.0);
    });
}

#[gpui_kit::test]
fn typing_brings_a_shifted_pane_to_its_rows_at_once(cx: &mut TestAppContext) {
    with_smooth_pane(cx, 1100, true, |cx, pane| {
        let row = pane.row(cx);
        points(cx, pane, 2.4 * row);
        assert!(shift(cx, pane) > 0.0 && pane.up(cx) > 0);
        cx.update_window(pane.handle, |_, window, cx| {
            pane.view.update(cx, |view, cx| view.commit_input("a", window, cx));
        })
        .expect("the window is open");
        assert_eq!(shift(cx, pane), 0.0, "what is typed does not land between two rows");
        assert_eq!(pane.up(cx), 0, "typing took the pane to the live screen, as it always does");
    });
}

#[gpui_kit::test]
fn the_pointer_finds_the_cell_under_it_in_a_pane_that_is_shifted(cx: &mut TestAppContext) {
    with_smooth_pane(cx, 1110, false, |cx, pane| {
        let row = pane.row(cx);
        points(cx, pane, 3.0 * row + 6.0);
        pane.draw(cx);
        let (offset, shifted) = (pane.up(cx) as i32, shift(cx, pane));
        assert_eq!(offset, 3);
        let origin = cx.update(|cx| pane.view.read(cx).geometry.bounds.origin);
        let cell = cx.update(|cx| pane.view.read(cx).geometry.cell);
        // The middle of the fifth row of the pane, which is where it was drawn.
        let at = point(origin.x + cell.width * 4.5, origin.y + px(shifted + 4.5 * row));
        let found = cx.update(|cx| pane.view.read(cx).grid_point(at, cx));
        assert_eq!((found.0.column.0, found.0.line.0), (4, 4 - offset), "the row the pointer is on, and the line it shows");
        // In the strip that the shift opens, the pointer is on the line above the first row (there is one: the pane has a history).
        let strip = point(origin.x + cell.width * 0.5, origin.y + px(shifted / 2.0));
        let found = cx.update(|cx| pane.view.read(cx).grid_point(strip, cx));
        assert_eq!(found.0.line.0, -offset - 1, "the strip shows the line above the first row");
        // A pane at rest is what it was.
        frames(cx, pane, 300);
        assert_eq!(shift(cx, pane), 0.0);
        let at = point(origin.x + cell.width * 4.5, origin.y + px(4.5 * row));
        let found = cx.update(|cx| pane.view.read(cx).grid_point(at, cx));
        assert_eq!(found.0.line.0, 4 - pane.up(cx) as i32);
    });
}

#[gpui_kit::test]
fn a_pane_that_is_asked_for_less_motion_keeps_whole_rows_with_smooth_scrolling_on(cx: &mut TestAppContext) {
    let _guard = crate::probe::lock_window();
    let _clock = crate::widgets::step_clock_in_test();
    for attempt in 0..40 * crate::testkit::slack() {
        let pane = Pane::open(cx, 1120 + attempt);
        cx.update(|cx| pane.view.update(cx, |view, _| view.set_scrolling(1.0, true, true)));
        if motion(cx, false) {
            std::thread::sleep(Duration::from_millis(25));
            continue;
        }
        let row = pane.row(cx);
        points(cx, &pane, 0.5 * row);
        assert_eq!((pane.up(cx), shift(cx, &pane)), (0, 0.0), "no shift where less motion is asked for");
        pane.notches(cx, 4.0, Modifiers::none());
        assert_eq!(pane.up(cx), 4, "a notch is whole at once");
        assert!(!cx.update(|cx| pane.view.read(cx).smooth.active()));
        motion(cx, true);
        return;
    }
    panic!("the system's motion would not stay off for this test");
}

/// How many frames of the pane were asked for, by what: `mine` is the refreshes of the display in which the pane's own motion asked for the next
/// frame (`TerminalView::advance_smooth`), `any` the refreshes in which anything in the window did (the history bar that fades in and out asks as
/// well, by the real clock, which a test that steps the executor's by hand does not move: its asks are in `any` and are no part of the proof).
struct Asked {
    mine: u32,
    any: u32,
}

/// Frames asked in `ms` of a display of `hz`, taken as the platform's frame loop takes them (`widgets::idle_frames_tests` is the model): at each
/// refresh the callbacks of the frame before run, and the window is drawn if one of them asked for it.
fn frames_asked(cx: &mut TestAppContext, pane: &Pane, asked: &Entity<Asked>, hz: u64, ms: u64) -> Asked {
    let step = Duration::from_micros(1_000_000 / hz);
    let asks = |cx: &mut TestAppContext| cx.update(|cx| pane.view.read(cx).smooth_asks);
    let mut counted = Asked { mine: 0, any: 0 };
    let mut seen = cx.update(|cx| asked.read(cx).any);
    for _ in 0..(hz * ms / 1000) {
        cx.executor().advance_clock(step);
        crate::widgets::advance_clock(step);
        cx.run_until_parked();
        cx.update_window(pane.handle, |_, window, cx| window.simulate_next_frame(cx)).expect("the window is open");
        let now = cx.update(|cx| asked.read(cx).any);
        if now > seen {
            seen = now;
            counted.any += 1;
            let before = asks(cx);
            cx.update_window(pane.handle, |_, window, cx| window.render_frame(cx)).expect("the window is open");
            // One refresh is one ask, however many times the window was drawn in it.
            counted.mine += u32::from(asks(cx) > before);
        }
    }
    counted
}

#[gpui_kit::test]
fn the_pane_asks_for_frames_only_while_it_moves(cx: &mut TestAppContext) {
    with_smooth_pane(cx, 1130, true, |cx, pane| {
        let asked = cx.update(|cx| {
            let asked = cx.new(|_| Asked { mine: 0, any: 0 });
            asked.update(cx, |_, cx| cx.observe(&pane.view, |asked, _, _| asked.any += 1).detach());
            asked
        });
        let row = pane.row(cx);
        for hz in [60u64, 120] {
            // At rest: none of its own.
            let idle = frames_asked(cx, pane, &asked, hz, 1000);
            assert_eq!(idle.mine, 0, "a pane at rest asks for no frame at {hz} Hz");
            // Moved by hand, then still: frames until it has settled (the hand's 50 ms of waiting, and the 100 ms of the slide), a bounded
            // number, and none after.
            points(cx, pane, 0.6 * row);
            let moving = frames_asked(cx, pane, &asked, hz, 400);
            let quiet = frames_asked(cx, pane, &asked, hz, 1000);
            eprintln!(
                "smooth_frames: {hz:>3} Hz  its own frames while it settled {:>3} (any {:>3}), after it {} (any {})",
                moving.mine, moving.any, quiet.mine, quiet.any
            );
            assert!(moving.mine >= 2, "it asks while it moves: {}", moving.mine);
            assert!(moving.mine <= (hz as u32 * 170 / 1000) + 2, "and for no longer than the settling takes: {}", moving.mine);
            assert_eq!(quiet.mine, 0, "a pane that has settled asks for no frame at {hz} Hz");
            assert_eq!(shift(cx, pane), 0.0);
        }
    });
}
