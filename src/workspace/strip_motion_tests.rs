//! The margin that keeps the strip of the horizontal tabs that hides (`tabs_hide = "auto"` with `tabs = "horizontal"`) and the way it moves, in windows of GPUI's test platform with stand-in panes: a pointer that has
//! left the band by twelve points still keeps the strip and one that goes further loses it with no time passed, and the strip comes in and goes out over 120 ms, fading and sliding eight points toward its own
//! edge, on the ease-out coming and the ease-in going, a fade that is turned round half way starting from what was drawn. These are Rex Beta's own numbers (the band, as deep as the row, is in `strip_hide_tests.rs`);
//! the list's drawer keeps its six points and its 400 ms (`sidebar/hide_tests.rs` and `sidebar/hide_reach_tests.rs` say so). The time in these tests is the test's (`sidebar_hide_tests::pass`), never the wall's.

use super::popover_kit::spots;
use super::sidebar_hide_tests::{draw, leave, motion, pass, point_at, press_at, read, type_key};
use super::strip_bottom_tests::{WINDOW_HEIGHT, frames, panes_span, spot, strip_scene};
use super::strip_hide::Fade;
use super::*;
use crate::config::{StripAt, TabsHide, TabsLayout};
use crate::design::motion::{self as tempo, Curve};
use gpui_kit::TestAppContext;
use std::time::{Duration, Instant};

/// Across the window, and a place over the panes that is far from both edges.
const ALONG: f32 = 500.0;
const OVER_THE_PANES: f32 = 300.0;
/// How close two numbers of a curve are, for the float arithmetic of a clock that is whole milliseconds.
const NEAR: f32 = 1e-3;

fn up(cx: &mut TestAppContext, workspace: &Entity<Workspace>) -> bool {
    read(cx, workspace, |ws| ws.strip_is_up())
}

/// How much of the strip is there in the frame that was drawn last, which is what its opacity and its slide are.
fn out(cx: &mut TestAppContext, workspace: &Entity<Workspace>) -> f32 {
    read(cx, workspace, |ws| ws.strip_out())
}

/// The y of a place `depth` points above the window's foot: the strip at the foot has its edge there.
fn above_the_foot(depth: f32) -> f32 {
    WINDOW_HEIGHT - depth
}

#[gpui_kit::test]
fn a_pointer_that_has_left_the_band_by_twelve_points_keeps_the_strip_and_one_that_goes_further_loses_it_with_no_time_passed(cx: &mut TestAppContext) {
    let (_held, handle, workspace) = strip_scene(cx, 1000.0, 3, TabsLayout::Horizontal, StripAt::Bottom, TabsHide::Auto);
    let row = foot_row();
    point_at(cx, handle, ALONG, above_the_foot(2.0));
    assert!(up(cx, &workspace), "the band brought it");
    // In the margin it is kept, for as long as the pointer stays: the margin is the only thing that keeps it, and there is no clock.
    point_at(cx, handle, ALONG, above_the_foot(row + 11.9));
    assert!(up(cx, &workspace), "11.9 points past the band: kept");
    pass(cx, handle, 5000);
    assert!(up(cx, &workspace), "and kept for as long as the pointer is there: nothing runs out");
    // Twelve past the band it is gone at once: the same event that moved the pointer put it away, and no time has passed since.
    point_at(cx, handle, ALONG, above_the_foot(row + crate::design::STRIP_MARGIN));
    assert!(!up(cx, &workspace), "12 points past the band: gone with no time passed");
    // The margin does not bring it, and the band brings it again at once.
    point_at(cx, handle, ALONG, above_the_foot(row + 6.0));
    assert!(!up(cx, &workspace), "the margin brings nothing");
    point_at(cx, handle, ALONG, above_the_foot(row - 1.0));
    assert!(up(cx, &workspace), "the band brings it again");
    // Out of the window it is gone at once too, here through the foot.
    leave(cx, handle, ALONG, WINDOW_HEIGHT - 1.0);
    assert!(!up(cx, &workspace), "out of the window: gone with no time passed");
}

#[gpui_kit::test]
fn a_press_in_the_margin_is_a_press_over_the_panes_and_puts_the_strip_away_while_a_press_in_its_row_does_not(cx: &mut TestAppContext) {
    let (_held, handle, workspace) = strip_scene(cx, 1000.0, 3, TabsLayout::Horizontal, StripAt::Bottom, TabsHide::Auto);
    let row = foot_row();
    point_at(cx, handle, ALONG, above_the_foot(2.0));
    // In the rim before the first piece, in the row: the row's own.
    point_at(cx, handle, 3.0, above_the_foot(row / 2.0));
    press_at(cx, handle, 3.0, above_the_foot(row / 2.0), 1);
    assert!(up(cx, &workspace), "a press in the row is the row's own");
    // Just above the row the strip is still kept, but the place is the pane's: the press puts the strip away.
    point_at(cx, handle, ALONG, above_the_foot(row + 6.0));
    assert!(up(cx, &workspace), "the margin keeps it");
    press_at(cx, handle, ALONG, above_the_foot(row + 6.0), 1);
    assert!(!up(cx, &workspace), "a press in the margin is not the strip's");
}

#[gpui_kit::test]
fn the_strip_at_the_foot_comes_in_over_120_ms_fading_and_sliding_eight_points_up_and_goes_out_the_same_way_over_panes_that_do_not_move(cx: &mut TestAppContext) {
    let (_held, handle, workspace) = strip_scene(cx, 1000.0, 3, TabsLayout::Horizontal, StripAt::Bottom, TabsHide::Auto);
    assert!(motion(cx, true), "motion is wanted in this test");
    draw(cx, handle);
    assert_eq!(tempo::STRIP, Duration::from_millis(120));
    let before = panes_span(cx, &workspace);
    let rest = WINDOW_HEIGHT - foot_row();
    point_at(cx, handle, ALONG, above_the_foot(2.0));
    assert_eq!(out(cx, &workspace), 0.0, "the clock is the test's and adds no time: the first frame is the start of the fade");
    // Half the time in: the fade is where the ease-out puts it, and the strip stands the rest of the eight points low.
    pass(cx, handle, 60);
    let half = out(cx, &workspace);
    assert!((half - Curve::EASE_OUT.at(0.5)).abs() < NEAR, "60 ms into the way in: {half}");
    assert!(half > 0.5 && half < 1.0, "the ease-out is past half way at half the time: {half}");
    let y = spot(cx, handle, "strip-foot")[1];
    let missing = crate::design::STRIP_SLIDE * (1.0 - half);
    assert!((y - (rest + missing)).abs() <= 0.6, "{missing} of the {} points still to slide: the row is at {y}, at rest {rest}", crate::design::STRIP_SLIDE);
    assert_eq!(panes_span(cx, &workspace), before, "the panes do not move while it comes");
    pass(cx, handle, 60);
    assert_eq!(out(cx, &workspace), 1.0, "whole at the end of its 120 ms");
    assert!((spot(cx, handle, "strip-foot")[1] - rest).abs() <= 0.6, "and at rest in its row");
    // Out again, with the key: the way back is the ease-in over the same time.
    type_key(cx, handle, "escape");
    pass(cx, handle, 60);
    let half = out(cx, &workspace);
    assert!((half - (1.0 - Curve::EASE_IN.at(0.5))).abs() < NEAR, "60 ms into the way out: {half}");
    assert!(half > 0.5 && half < 1.0, "the ease-in lingers: more than half of it is still there at half the time: {half}");
    let y = spot(cx, handle, "strip-foot")[1];
    let missing = crate::design::STRIP_SLIDE * (1.0 - half);
    assert!((y - (rest + missing)).abs() <= 0.6, "going out it slides the same eight points: the row is at {y}, at rest {rest}");
    assert_eq!(panes_span(cx, &workspace), before, "the panes do not move while it goes");
    pass(cx, handle, 60);
    assert!(spots(cx, handle, "strip-foot").is_empty(), "gone at the end of its 120 ms");
    assert_eq!(out(cx, &workspace), 0.0);
    assert!(motion(cx, false));
}

#[gpui_kit::test]
fn a_fade_that_is_turned_round_half_way_starts_from_what_was_drawn_and_takes_its_own_120_ms(cx: &mut TestAppContext) {
    let (_held, handle, workspace) = strip_scene(cx, 1000.0, 3, TabsLayout::Horizontal, StripAt::Bottom, TabsHide::Auto);
    assert!(motion(cx, true), "motion is wanted in this test");
    draw(cx, handle);
    point_at(cx, handle, ALONG, above_the_foot(2.0));
    pass(cx, handle, 60);
    let drawn = out(cx, &workspace);
    assert!(drawn > 0.5 && drawn < 1.0, "half way in: {drawn}");
    // Turned round at that moment (the key puts it away): the first frame of the way out is what the last frame of the way in was, not a jump to whole and not to nothing.
    type_key(cx, handle, "escape");
    assert!((out(cx, &workspace) - drawn).abs() < NEAR, "the way out begins from {drawn}: {}", out(cx, &workspace));
    pass(cx, handle, 30);
    let later = out(cx, &workspace);
    assert!(later < drawn && later > 0.0, "and goes down from there: {later} from {drawn}");
    // It is 120 ms from where it was turned, not from whole: 30 ms in, the strip has 90 to go.
    pass(cx, handle, 89);
    assert!(out(cx, &workspace) > 0.0 && !spots(cx, handle, "strip-foot").is_empty(), "119 ms after it was turned: not yet gone");
    pass(cx, handle, 1);
    assert!(spots(cx, handle, "strip-foot").is_empty() && out(cx, &workspace) == 0.0, "120 ms after: gone");
    // The other way round: half way out, brought back, it goes up from what was drawn.
    point_at(cx, handle, ALONG, OVER_THE_PANES);
    point_at(cx, handle, ALONG, above_the_foot(2.0));
    pass(cx, handle, 120);
    assert_eq!(out(cx, &workspace), 1.0);
    point_at(cx, handle, ALONG, OVER_THE_PANES);
    pass(cx, handle, 60);
    let going = out(cx, &workspace);
    assert!(going > 0.0 && going < 1.0, "half way out: {going}");
    point_at(cx, handle, ALONG, above_the_foot(2.0));
    assert!((out(cx, &workspace) - going).abs() < NEAR, "brought back, it comes from {going}: {}", out(cx, &workspace));
    pass(cx, handle, 120);
    assert_eq!(out(cx, &workspace), 1.0, "and is whole 120 ms after");
    assert!(motion(cx, false));
}

#[gpui_kit::test]
fn the_strip_along_the_top_fades_in_the_bars_row_and_slides_eight_points_down_from_its_edge(cx: &mut TestAppContext) {
    let (_held, handle, workspace) = strip_scene(cx, 1000.0, 3, TabsLayout::Horizontal, StripAt::Top, TabsHide::Auto);
    assert!(motion(cx, true), "motion is wanted in this test");
    draw(cx, handle);
    let before = panes_span(cx, &workspace);
    point_at(cx, handle, ALONG, 2.0);
    pass(cx, handle, 120);
    assert_eq!(out(cx, &workspace), 1.0);
    let rest = spot(cx, handle, "new-tab")[1];
    // Out and in again, half way: the plus stands the rest of the eight points above its place, toward the top edge it comes from.
    point_at(cx, handle, ALONG, OVER_THE_PANES);
    pass(cx, handle, 120);
    assert!(spots(cx, handle, "tab-strip").is_empty(), "gone after 120 ms");
    point_at(cx, handle, ALONG, 2.0);
    pass(cx, handle, 60);
    let half = out(cx, &workspace);
    assert!((half - Curve::EASE_OUT.at(0.5)).abs() < NEAR, "60 ms into the way in: {half}");
    let y = spot(cx, handle, "new-tab")[1];
    let missing = crate::design::STRIP_SLIDE * (1.0 - half);
    assert!((y - (rest - missing)).abs() <= 0.6, "{missing} of the {} points still to slide, toward the top: the plus is at {y}, at rest {rest}", crate::design::STRIP_SLIDE);
    assert_eq!(panes_span(cx, &workspace), before, "the panes do not move for it");
    pass(cx, handle, 60);
    assert!((spot(cx, handle, "new-tab")[1] - rest).abs() <= 0.6, "at rest in the bar's row after 120 ms");
    assert!(motion(cx, false));
}

#[gpui_kit::test]
fn where_motion_is_not_wanted_the_strip_is_there_at_once_and_gone_at_once(cx: &mut TestAppContext) {
    let (_held, handle, workspace) = strip_scene(cx, 1000.0, 3, TabsLayout::Horizontal, StripAt::Bottom, TabsHide::Auto);
    assert!(motion(cx, false));
    point_at(cx, handle, ALONG, above_the_foot(2.0));
    frames(cx, handle);
    assert_eq!(out(cx, &workspace), 1.0, "whole in the first frames, with no time passed");
    assert!((spot(cx, handle, "strip-foot")[1] - (WINDOW_HEIGHT - foot_row())).abs() <= 0.6, "at rest, with no slide");
    point_at(cx, handle, ALONG, OVER_THE_PANES);
    frames(cx, handle);
    assert!(spots(cx, handle, "strip-foot").is_empty() && out(cx, &workspace) == 0.0, "and gone at once");
}

#[test]
fn a_fade_is_on_the_ease_out_coming_in_and_the_ease_in_going_out_and_is_whole_at_120_ms() {
    let start = Instant::now();
    let after = |ms: u64| start + Duration::from_millis(ms);
    let coming = Fade { from: 0.0, to: 1.0, since: start };
    for ms in [0, 1, 15, 30, 60, 90, 119] {
        let wanted = Curve::EASE_OUT.at(ms as f32 / 120.0);
        assert!((coming.at(after(ms)) - wanted).abs() < NEAR, "coming in, {ms} ms: {} and not {wanted}", coming.at(after(ms)));
    }
    assert_eq!((coming.at(after(120)), coming.at(after(900))), (1.0, 1.0), "it comes to rest in its place to the last bit");
    assert!(!coming.over(after(119)) && coming.over(after(120)), "its time is 120 ms");
    let going = Fade { from: 1.0, to: 0.0, since: start };
    for ms in [0, 1, 15, 30, 60, 90, 119] {
        let wanted = 1.0 - Curve::EASE_IN.at(ms as f32 / 120.0);
        assert!((going.at(after(ms)) - wanted).abs() < NEAR, "going out, {ms} ms: {} and not {wanted}", going.at(after(ms)));
    }
    assert_eq!((going.at(after(120)), going.at(after(900))), (0.0, 0.0));
    assert!(going.at(after(60)) > 0.5, "the ease-in lingers before it goes: more than half is there at half the time");
    assert!(coming.at(after(60)) > 0.5, "and the ease-out is quick at first");
    // A fade that begins from what was drawn begins there and takes its whole time to reach the end.
    let turned = Fade { from: 0.4, to: 0.0, since: start };
    assert_eq!(turned.at(start), 0.4);
    assert_eq!(turned.at(after(120)), 0.0);
    assert!(turned.at(after(60)) < 0.4 && turned.at(after(60)) > 0.0);
}
