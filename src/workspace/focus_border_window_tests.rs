//! The line round the pane that has the keyboard, in a window (`focus_border_color`, `focus_border_strength`, `focus_border_animation`: item t3 of
//! `build107_rex_p1a_panes_focus_and_fade`): the one point line in the theme's colour (`thin`) is the pane's own border and nothing is added; any other look is a line drawn over the panes
//! that a script knows as `pane-focus-line`, which glides or fades from a pane to the next. GPUI's test window on the pinned motion clock.

use super::door_tests::{quiet_workspace, tab_of};
use super::popover_kit::{spots, window};
use super::*;
use crate::config::{FocusBorderAnimation, FocusBorderColor, FocusBorderStrength};
use gpui_kit::{AnyWindowHandle, TestAppContext};
use std::time::Duration;

fn open(
    cx: &mut TestAppContext,
    panes: &[PaneId],
    colour: FocusBorderColor,
    strength: FocusBorderStrength,
    animation: FocusBorderAnimation,
) -> (crate::probe::WindowGuard, AnyWindowHandle, Entity<Workspace>) {
    let (guard, handle, view) = window(cx, |window, cx| {
        let mut ws = quiet_workspace(window, cx);
        ws.config.focus_border_color = colour;
        ws.config.focus_border_strength = strength;
        ws.config.focus_border_animation = animation;
        tab_of(&mut ws, panes, "panes", window, cx);
        ws
    });
    go_to(cx, handle, &view, panes[0]);
    (guard, handle, view)
}

/// `open`, for a window whose config is what `set` makes of the defaults.
fn open_with(cx: &mut TestAppContext, panes: &[PaneId], set: impl FnOnce(&mut Config)) -> (crate::probe::WindowGuard, AnyWindowHandle, Entity<Workspace>) {
    let (guard, handle, view) = window(cx, |window, cx| {
        let mut ws = quiet_workspace(window, cx);
        set(&mut ws.config);
        tab_of(&mut ws, panes, "panes", window, cx);
        ws
    });
    go_to(cx, handle, &view, panes[0]);
    (guard, handle, view)
}

fn go_to(cx: &mut TestAppContext, handle: AnyWindowHandle, view: &Entity<Workspace>, pane: PaneId) {
    cx.update_window(handle, |_, window, cx| {
        view.update(cx, |ws, cx| {
            ws.tabs[0].focused = pane;
            ws.focus_current(window, cx);
        })
    })
    .expect("the window is open");
}

/// The line moves on the motion clock, which in a test is pinned: it moves only by this.
fn pass(cx: &mut TestAppContext, time: Duration) {
    cx.executor().advance_clock(time);
    crate::widgets::advance_clock(time);
    cx.run_until_parked();
}

fn lines(cx: &mut TestAppContext, handle: AnyWindowHandle) -> std::collections::BTreeMap<String, [f32; 4]> {
    spots(cx, handle, "pane-focus-line")
}

/// Where a pane is drawn, in the window's own points: its head sits inside the pane's one point of border, so the box begins a point before the head and is
/// two points wider than it, and its height is the layout's (the probe boxes are the window's, the layout's are before the scale; at 1.0 they are one).
fn rect(cx: &mut TestAppContext, handle: AnyWindowHandle, view: &Entity<Workspace>, pane: PaneId) -> [f32; 4] {
    let heads = spots(cx, handle, "pane-head-");
    let head = *heads.get(&format!("pane-head-{pane}")).unwrap_or_else(|| panic!("the head of the pane {pane} is drawn: {heads:?}"));
    let high = cx.update(|cx| view.read(cx).layout.rect_of(pane)).expect("the pane is drawn").h;
    [head[0] - 1.0, head[1] - 1.0, head[2] + 2.0, high]
}

/// What the probe of a line that is `width` points thick says of the box it is laid on: `probe::named` puts a canvas in the element, and a canvas begins
/// inside the element's border, so the box it names is the pane's, taken in by the line's thickness on each side.
fn inside(pane: [f32; 4], width: f32) -> [f32; 4] {
    [pane[0] + width, pane[1] + width, pane[2] - 2.0 * width, pane[3] - 2.0 * width]
}

/// Where the probe of the line is to be when it is at `pane`, for a line of this strength.
fn line_at(cx: &mut TestAppContext, handle: AnyWindowHandle, view: &Entity<Workspace>, pane: PaneId, strength: FocusBorderStrength) -> [f32; 4] {
    inside(rect(cx, handle, view, pane), strength.width())
}

/// The two boxes are the same place: a point is the most that a line and the pane's own box may differ by, in the left, the top, the width and the height.
fn near(a: [f32; 4], b: [f32; 4]) -> bool {
    a.iter().zip(b).all(|(a, b)| (a - b).abs() < 1.0)
}

// DELETED the pin `at_the_defaults_nothing_is_added_to_the_pane_own_border`: it fixed the look (a window with nothing chosen draws the line over the pane now), and no new pin says what the
// defaults are. What stays is the logic: the one point line that a person chooses with `thin` is the pane's own border and nothing is drawn for it.
#[gpui_kit::test]
fn with_the_one_point_line_chosen_nothing_is_added_to_the_pane_own_border(cx: &mut TestAppContext) {
    let _clock = crate::widgets::step_clock_in_test();
    let (_guard, handle, _view) = open(cx, &[1, 2], FocusBorderColor::Default, FocusBorderStrength::Thin, FocusBorderAnimation::None);
    assert!(lines(cx, handle).is_empty(), "the one point line is the pane's own, and no element is drawn for it");
}

#[gpui_kit::test]
fn a_chosen_colour_or_strength_is_a_line_over_the_pane_that_has_the_keyboard(cx: &mut TestAppContext) {
    let _clock = crate::widgets::step_clock_in_test();
    for (colour, strength) in [
        (FocusBorderColor::Accent, FocusBorderStrength::Strong),
        (FocusBorderColor::Default, FocusBorderStrength::Normal),
        (FocusBorderColor::Cyan, FocusBorderStrength::Thin),
    ] {
        let (_guard, handle, view) = open(cx, &[1, 2, 3], colour, strength, FocusBorderAnimation::None);
        let found = lines(cx, handle);
        let at = found.get("pane-focus-line").copied().unwrap_or_else(|| panic!("{colour:?} {strength:?}: a line is drawn; there are {found:?}"));
        let first = line_at(cx, handle, &view, 1, strength);
        assert!(near(at, first), "{colour:?} {strength:?}: it is the box of the pane that has the keyboard: {at:?} against {first:?}");
        go_to(cx, handle, &view, 3);
        let found = lines(cx, handle);
        let third = line_at(cx, handle, &view, 3, strength);
        assert!(near(found["pane-focus-line"], third), "{colour:?} {strength:?}: and it moves at once: {found:?} against {third:?}");
        assert_eq!(found.len(), 1, "one line only: {found:?}");
    }
}

#[gpui_kit::test]
fn a_pane_alone_has_no_line(cx: &mut TestAppContext) {
    let _clock = crate::widgets::step_clock_in_test();
    let (_guard, handle, _view) = open(cx, &[1], FocusBorderColor::Accent, FocusBorderStrength::Strong, FocusBorderAnimation::Glide);
    assert!(lines(cx, handle).is_empty(), "as today's border is drawn only where a tab has more than one pane");
}

#[gpui_kit::test]
fn a_glide_goes_from_the_old_pane_to_the_new_one_and_stops_there(cx: &mut TestAppContext) {
    let _clock = crate::widgets::step_clock_in_test();
    let (_guard, handle, view) = open(cx, &[1, 2], FocusBorderColor::Accent, FocusBorderStrength::Normal, FocusBorderAnimation::Glide);
    let (at, first) = (lines(cx, handle)["pane-focus-line"], line_at(cx, handle, &view, 1, FocusBorderStrength::Normal));
    assert!(near(at, first), "at rest it is at the pane that has the keyboard: {at:?} against {first:?}");
    go_to(cx, handle, &view, 2);
    let (one, two) = (line_at(cx, handle, &view, 1, FocusBorderStrength::Normal), line_at(cx, handle, &view, 2, FocusBorderStrength::Normal));
    let begun = lines(cx, handle)["pane-focus-line"];
    assert!(near(begun, one), "it begins at the old pane: {begun:?} against {one:?}");
    pass(cx, Duration::from_millis(40));
    let mid = lines(cx, handle)["pane-focus-line"];
    assert!(mid[0] > one[0] + 2.0 && mid[0] < two[0] - 2.0, "on its way between the two: {mid:?} ({one:?} to {two:?})");
    pass(cx, Duration::from_millis(400));
    assert!(near(lines(cx, handle)["pane-focus-line"], two), "and it stops at the new pane");
}

#[gpui_kit::test]
fn a_fade_lets_the_old_line_go_out_while_the_new_one_comes_in(cx: &mut TestAppContext) {
    let _clock = crate::widgets::step_clock_in_test();
    let (_guard, handle, view) = open(cx, &[1, 2], FocusBorderColor::Text, FocusBorderStrength::Strong, FocusBorderAnimation::Fade);
    go_to(cx, handle, &view, 2);
    let found = lines(cx, handle);
    let (first, second) = (line_at(cx, handle, &view, 1, FocusBorderStrength::Strong), line_at(cx, handle, &view, 2, FocusBorderStrength::Strong));
    assert!(near(found["pane-focus-line"], second), "the new line is at the new pane at once: {found:?} against {second:?}");
    assert!(near(found["pane-focus-line-out"], first), "the old one is still at the old pane: {found:?} against {first:?}");
    pass(cx, Duration::from_millis(400));
    let found = lines(cx, handle);
    assert!(found.contains_key("pane-focus-line") && !found.contains_key("pane-focus-line-out"), "and it is gone when the fade is over: {found:?}");
}

#[gpui_kit::test]
fn a_pane_that_closes_hands_the_line_on_from_where_it_was(cx: &mut TestAppContext) {
    let _clock = crate::widgets::step_clock_in_test();
    let (_guard, handle, view) = open(cx, &[1, 2, 3], FocusBorderColor::Accent, FocusBorderStrength::Normal, FocusBorderAnimation::Glide);
    go_to(cx, handle, &view, 2);
    pass(cx, Duration::from_millis(400));
    let gone = line_at(cx, handle, &view, 2, FocusBorderStrength::Normal);
    cx.update_window(handle, |_, window, cx| {
        view.update(cx, |ws, cx| ws.request_close_pane(2, false, window, cx));
    })
    .expect("the window is open");
    let found = lines(cx, handle);
    let at = found.get("pane-focus-line").copied().expect("a line is drawn for the pane that has the keyboard now");
    let kept = cx.update(|cx| view.read(cx).tabs[0].focused);
    assert_ne!(kept, 2);
    let now = line_at(cx, handle, &view, kept, FocusBorderStrength::Normal);
    assert!(near(at, gone), "the line begins at the closed pane's place and goes to the one that is left: {at:?} ({gone:?} to {now:?})");
    // The pane that is left takes the room of the closed one on a spring of about half a second (b3449), and its head is read where it stands when that is over.
    pass(cx, Duration::from_millis(1000));
    let (at, last) = (lines(cx, handle)["pane-focus-line"], line_at(cx, handle, &view, kept, FocusBorderStrength::Normal));
    assert!(near(at, last), "and it is at the pane that is left: {at:?} against {last:?}");
}

#[gpui_kit::test]
fn a_line_that_is_turned_off_is_not_drawn_in_any_colour_strength_or_movement_and_the_pane_in_front_has_no_border_of_its_own(cx: &mut TestAppContext) {
    let _clock = crate::widgets::step_clock_in_test();
    for (colour, strength, animation) in [
        (FocusBorderColor::Default, FocusBorderStrength::Thin, FocusBorderAnimation::None),
        (FocusBorderColor::Default, FocusBorderStrength::Normal, FocusBorderAnimation::None),
        (FocusBorderColor::Accent, FocusBorderStrength::Strong, FocusBorderAnimation::Glide),
        (FocusBorderColor::Cyan, FocusBorderStrength::Thin, FocusBorderAnimation::Fade),
    ] {
        let (_guard, handle, view) = open_with(cx, &[1, 2, 3], |config| {
            config.focus_border = false;
            config.focus_border_color = colour;
            config.focus_border_strength = strength;
            config.focus_border_animation = animation;
        });
        assert!(lines(cx, handle).is_empty(), "{colour:?} {strength:?} {animation:?}: off draws no line over the pane");
        go_to(cx, handle, &view, 3);
        pass(cx, Duration::from_millis(400));
        assert!(lines(cx, handle).is_empty(), "{colour:?} {strength:?} {animation:?}: nor after the keyboard has moved on");
        assert!(!cx.update(|cx| focus_border::Look::of(&view.read(cx).config).is_today()), "{colour:?} {strength:?}: and the one point border of the pane is not drawn for it either");
    }
}

#[gpui_kit::test]
fn the_line_that_is_turned_off_and_on_in_a_window_that_is_open_goes_and_comes_back_where_it_was(cx: &mut TestAppContext) {
    let _clock = crate::widgets::step_clock_in_test();
    // Two points is chosen, so that the line is one that is drawn over the pane whatever a window has when the file says nothing.
    let strength = FocusBorderStrength::Normal;
    let (_guard, handle, view) = open_with(cx, &[1, 2], |config| config.focus_border_strength = strength);
    let set = |cx: &mut TestAppContext, on: bool| {
        cx.update_window(handle, |_, _, cx| view.update(cx, |ws, cx| {
            ws.config.focus_border = on;
            cx.notify();
        }))
        .expect("the window is open");
    };
    let before = lines(cx, handle)["pane-focus-line"];
    set(cx, false);
    assert!(lines(cx, handle).is_empty(), "turned off, the line is gone at once");
    set(cx, true);
    let after = lines(cx, handle)["pane-focus-line"];
    assert!(near(after, before) && near(after, line_at(cx, handle, &view, 1, strength)), "turned on, it is at the pane that has the keyboard again: {after:?} against {before:?}");
}

#[gpui_kit::test]
fn less_of_the_colour_is_a_line_over_the_pane_at_the_same_place_even_where_all_of_it_is_the_pane_own_border(cx: &mut TestAppContext) {
    let _clock = crate::widgets::step_clock_in_test();
    let strength = FocusBorderStrength::Thin;
    // The one point line in the theme's colour with no movement is the pane's own border and no element is drawn for it; with less of the colour it is a line over the pane, in the same place.
    {
        let (_guard, handle, _view) = open_with(cx, &[1, 2], |config| config.focus_border_strength = strength);
        assert!(lines(cx, handle).is_empty(), "at all of the colour the pane draws its own border");
    }
    for opacity in [0.9, 0.5, 0.1] {
        let (_guard, handle, view) = open_with(cx, &[1, 2], |config| {
            config.focus_border_strength = strength;
            config.focus_border_opacity = opacity;
        });
        let found = lines(cx, handle);
        let at = found.get("pane-focus-line").copied().unwrap_or_else(|| panic!("{opacity}: a line is drawn; there are {found:?}"));
        assert!(near(at, line_at(cx, handle, &view, 1, strength)), "{opacity}: it is at the pane that has the keyboard: {at:?}");
    }
}
