//! A zoom that a button or a key sets glides to its size in 150 ms, and the wheel's does not (b3409). The sheet SAYS the size it was set to at once (what a script reads in `describe`), and
//! DRAWS the size in between until the glide is over: what is read here is `painted_percent`, which is what the next paint uses, with the motion clock stepped by hand. A drag, an arrow and
//! the wheel start from where the picture is on its way, not from the size it is going to, and a window that asks for less motion has the whole step in the frame after the press.

use super::*;
use std::time::Duration;

/// How large the picture is drawn now, in percent of the screen's pixels.
pub(super) fn painted(cx: &mut TestAppContext, view: &Entity<PictureViewer>) -> f32 {
    cx.update(|cx| view.read(cx).painted_percent()).expect("the picture is drawn")
}

/// Time goes by on the motion clock, and the sheet is drawn again at it.
pub(super) fn later(cx: &mut TestAppContext, handle: AnyWindowHandle, view: &Entity<PictureViewer>, ms: u64) {
    crate::widgets::advance_clock(Duration::from_millis(ms));
    cx.update(|cx| view.update(cx, |_, cx| cx.notify()));
    settle(cx, handle);
}

/// The middle of the control of this name, in the window's points.
fn middle_of(cx: &mut TestAppContext, handle: AnyWindowHandle, name: &str) -> (f32, f32) {
    let found = boxes(cx, handle);
    let at = *found.get(name).unwrap_or_else(|| panic!("{name} is drawn: {:?}", found.keys().collect::<Vec<_>>()));
    (at.0 + at.2 / 2.0, at.1 + at.3 / 2.0)
}

#[gpui_kit::test]
fn a_zoom_that_a_key_or_a_button_sets_glides_over_150_ms_while_the_sheet_says_the_size_it_set_at_once(cx: &mut TestAppContext) {
    let _clock = crate::widgets::step_clock_in_test();
    let path = png("glide.png", 1600, 1000);
    let (_guard, handle, view) = viewer_window(cx, picture_of(&path), (800.0, 500.0));
    let fit = percent_of(&said(cx, &view));
    key(cx, handle, "+");
    let set = percent_of(&said(cx, &view));
    assert!((set / fit - 1.25).abs() < 0.05, "the sheet says the size it was set to at once: {fit} then {set}");
    let begun = painted(cx, &view);
    assert!((begun - fit).abs() < 0.6, "and draws the size it was at in the frame after the key: {begun}, the fit was {fit}");
    later(cx, handle, &view, 40);
    let on_its_way = painted(cx, &view);
    assert!(on_its_way > fit + 0.6 && on_its_way < set - 0.6, "40 ms in it is on its way, neither where it was nor where it goes: {fit} {on_its_way} {set}");
    later(cx, handle, &view, 120);
    let arrived = painted(cx, &view);
    assert!((arrived - set).abs() < 0.6, "160 ms in it has arrived: {arrived}, the size set was {set}");

    // The button of the bar is a zoom that a button sets: it glides too, from where the picture stands.
    let (x, y) = middle_of(cx, handle, "viewer-zoom-in");
    down(cx, handle, (x, y), 1);
    up(cx, handle, (x, y));
    let more = percent_of(&said(cx, &view));
    assert!((more / set - 1.25).abs() < 0.05, "the button is a step too: {set} then {more}");
    assert!((painted(cx, &view) - set).abs() < 0.6, "and the picture is drawn where it was when the button went down: {}", painted(cx, &view));
    later(cx, handle, &view, 200);
    assert!((painted(cx, &view) - more).abs() < 0.6, "and arrives: {}", painted(cx, &view));
}

#[gpui_kit::test]
fn the_fit_by_a_key_glides_back_and_the_sheet_says_fit_at_once(cx: &mut TestAppContext) {
    let _clock = crate::widgets::step_clock_in_test();
    let path = png("glide_fit.png", 1600, 1000);
    let (_guard, handle, view) = viewer_window(cx, picture_of(&path), (800.0, 500.0));
    let fit = percent_of(&said(cx, &view));
    for _ in 0..3 {
        key(cx, handle, "+");
        later(cx, handle, &view, 200);
    }
    let zoomed = painted(cx, &view);
    assert!(zoomed > fit * 1.8, "three steps up: {fit} then {zoomed}");
    key(cx, handle, "0");
    assert!(said(cx, &view).contains("fit"), "the sheet says fit at once: {:?}", said(cx, &view));
    assert!((painted(cx, &view) - zoomed).abs() < 0.6, "and draws the size it was at in the frame after the key: {}", painted(cx, &view));
    later(cx, handle, &view, 60);
    let on_its_way = painted(cx, &view);
    assert!(on_its_way < zoomed - 1.0 && on_its_way > fit + 1.0, "on its way down: {fit} {on_its_way} {zoomed}");
    later(cx, handle, &view, 140);
    assert!((painted(cx, &view) - fit).abs() < 0.6, "and arrived at the fit: {}", painted(cx, &view));
}

#[gpui_kit::test]
fn the_wheel_sets_its_size_at_once_and_a_wheel_in_the_middle_of_a_glide_goes_on_from_where_the_picture_is(cx: &mut TestAppContext) {
    let _clock = crate::widgets::step_clock_in_test();
    let path = png("glide_wheel.png", 1600, 1000);
    let (_guard, handle, view) = viewer_window(cx, picture_of(&path), (800.0, 500.0));
    let middle = middle_of_area(cx, handle);
    let fit = percent_of(&said(cx, &view));
    wheel(cx, handle, middle, 120.0);
    let turned = percent_of(&said(cx, &view));
    assert!(turned > fit * 1.2, "the wheel zoomed: {fit} then {turned}");
    assert!((painted(cx, &view) - turned).abs() < 0.6, "and the wheel's size is drawn at once, with no glide: {} for {turned}", painted(cx, &view));

    // A key begins a glide, and the wheel turns 40 ms into it: it goes on from the size that is drawn then, which is not the size that the key was going to.
    key(cx, handle, "+");
    later(cx, handle, &view, 40);
    let halfway = painted(cx, &view);
    let going_to = percent_of(&said(cx, &view));
    assert!(halfway > turned + 0.6 && halfway < going_to - 0.6, "in the middle of the key's glide: {turned} {halfway} {going_to}");
    wheel(cx, handle, middle, 120.0);
    let k = (120.0f32 * 0.0025).exp();
    let after = painted(cx, &view);
    assert!((after / halfway - k).abs() < 0.03, "the wheel's step is a factor on what was drawn, {halfway} then {after}, not on {going_to}");
    assert!((after - percent_of(&said(cx, &view))).abs() < 0.6, "and it is drawn at once: {after} for {:?}", said(cx, &view));
    later(cx, handle, &view, 300);
    assert!((painted(cx, &view) - after).abs() < 0.6, "and the glide that the key began is gone: {}", painted(cx, &view));
}

#[gpui_kit::test]
fn an_arrow_in_the_middle_of_a_glide_stops_it_where_it_is_and_pans_from_there(cx: &mut TestAppContext) {
    let _clock = crate::widgets::step_clock_in_test();
    let path = png("glide_pan.png", 1600, 1000);
    let (_guard, handle, view) = viewer_window(cx, picture_of(&path), (800.0, 500.0));
    for _ in 0..3 {
        key(cx, handle, "+");
        later(cx, handle, &view, 200);
    }
    let before = painted(cx, &view);
    key(cx, handle, "+");
    later(cx, handle, &view, 40);
    let halfway = painted(cx, &view);
    let going_to = percent_of(&said(cx, &view));
    assert!(halfway > before + 0.6 && halfway < going_to - 0.6, "a glide is on its way: {before} {halfway} {going_to}");
    key(cx, handle, "left");
    assert!((painted(cx, &view) - halfway).abs() < 0.6, "an arrow pans from the size that is drawn and does not carry the glide on: {halfway} then {}", painted(cx, &view));
    later(cx, handle, &view, 300);
    assert!((painted(cx, &view) - halfway).abs() < 0.6, "the glide stopped where the arrow found it: {}", painted(cx, &view));
}

#[gpui_kit::test]
fn a_press_on_the_picture_in_the_middle_of_a_glide_stops_it_where_it_is_and_a_drag_goes_on_from_there(cx: &mut TestAppContext) {
    let _clock = crate::widgets::step_clock_in_test();
    let path = png("glide_press.png", 1600, 1000);
    let (_guard, handle, view) = viewer_window(cx, picture_of(&path), (800.0, 500.0));
    for _ in 0..3 {
        key(cx, handle, "+");
        later(cx, handle, &view, 200);
    }
    key(cx, handle, "+");
    later(cx, handle, &view, 40);
    let halfway = painted(cx, &view);
    let going_to = percent_of(&said(cx, &view));
    assert!(halfway < going_to - 0.6, "a glide is on its way: {halfway} {going_to}");
    let (x, y) = middle_of_area(cx, handle);
    down(cx, handle, (x, y), 1);
    drag_to(cx, handle, (x - 30.0, y - 10.0));
    up(cx, handle, (x - 30.0, y - 10.0));
    assert!((painted(cx, &view) - halfway).abs() < 0.6, "a drag pans and does not zoom: it is drawn as large as it was when the hand came down: {halfway} then {}", painted(cx, &view));
    later(cx, handle, &view, 300);
    assert!((painted(cx, &view) - halfway).abs() < 0.6, "and the glide is gone: {}", painted(cx, &view));
}

#[gpui_kit::test]
fn with_less_motion_the_whole_step_is_drawn_in_the_frame_after_the_key(cx: &mut TestAppContext) {
    let _clock = crate::widgets::step_clock_in_test();
    let path = png("glide_calm.png", 1600, 1000);
    let (_guard, handle, view) = viewer_window(cx, picture_of(&path), (800.0, 500.0));
    super::super::effort_card::without_motion(cx, |cx| {
        let fit = percent_of(&said(cx, &view));
        key(cx, handle, "+");
        let set = percent_of(&said(cx, &view));
        assert!((set / fit - 1.25).abs() < 0.05, "one step: {fit} then {set}");
        assert!((painted(cx, &view) - set).abs() < 0.6, "a window that asked for less motion draws the whole step at once: {} for {set}", painted(cx, &view));
    });
}
