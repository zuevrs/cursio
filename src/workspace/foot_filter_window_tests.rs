//! The foot of the list as a filter (`b3342`): a pill with the funnel of the view in it, a field that takes the keyboard when it is pressed and widens while it has it or has words
//! in it, and a cross that takes the words back. A window of GPUI's test platform with stand-in panes, the clock of its motion stepped by hand and counted in the time of the
//! move (`foot_filter::EXPAND`).

use super::foot_filter::EXPAND;
use super::popover_kit::{click, spots};
use super::tab_list_rows_tests::{open, Opened};
use super::*;
use gpui_kit::test::TestWindowExt as _;
use gpui_kit::{AnyWindowHandle, TestAppContext};
use std::time::Duration;

// Numbers that no other test gives a pane.
const FRONT: PaneId = 9681;
const WORKS: PaneId = 9682;
const ASKS: PaneId = 9683;
const BETA_ONE: PaneId = 9684;
const BETA_TWO: PaneId = 9685;
const LOOSE: PaneId = 9686;

/// Six tabs in the full list, named as the words they are told by.
pub(super) fn six(cx: &mut TestAppContext) -> Opened {
    open(cx, &[(FRONT, "front"), (WORKS, "works"), (ASKS, "asks"), (BETA_ONE, "beta one"), (BETA_TWO, "beta two"), (LOOSE, "loose")], false)
}

/// Time goes by for the motion of the list, and a frame is drawn.
pub(super) fn later(cx: &mut TestAppContext, handle: AnyWindowHandle, time: Duration) {
    cx.executor().advance_clock(time);
    crate::widgets::advance_clock(time);
    cx.run_until_parked();
    cx.update_window(handle, |_, window, cx| window.render_frame(cx)).expect("the window is open");
}

/// Where a control was drawn in a frame drawn now: its left and top edge, its width and its height, as they were laid out and not as `spots` rounds them.
fn at(cx: &mut TestAppContext, handle: AnyWindowHandle, name: &str) -> (f32, f32, f32, f32) {
    spots(cx, handle, "");
    let (x, y, w, h, ..) = crate::probe::drawn_of(name).unwrap_or_else(|| panic!("{name} is not drawn:\n{}", crate::probe::all()));
    (x, y, w, h)
}

fn near(a: f32, b: f32) -> bool {
    (a - b).abs() < 0.6
}

/// The words are typed in the field that the pill has, as a hand does: a press on the field, then the keys.
pub(super) fn type_in_the_pill(cx: &mut TestAppContext, handle: AnyWindowHandle, words: &str) {
    click(cx, handle, "side-", "side-filter-field");
    type_more(cx, handle, words);
}

/// More words typed into the field that has the keyboard already: the keys only.
pub(super) fn type_more(cx: &mut TestAppContext, handle: AnyWindowHandle, words: &str) {
    cx.simulate_input(handle, words);
    later(cx, handle, Duration::ZERO);
}

/// What is typed in the field of the foot.
pub(super) fn typed(cx: &mut TestAppContext, view: &Entity<Workspace>) -> String {
    view.read_with(cx, |ws, cx| ws.foot_text(cx))
}

#[gpui_kit::test]
fn the_pill_widens_when_the_field_has_the_keyboard_and_is_short_again_when_it_has_none_and_nothing_typed(cx: &mut TestAppContext) {
    let (_guard, handle, _view, _clock) = six(cx);
    later(cx, handle, EXPAND * 2);
    let rest = at(cx, handle, "side-filter");
    let funnel = at(cx, handle, "side-eye");
    click(cx, handle, "side-", "side-filter-field");
    assert!(near(at(cx, handle, "side-filter").2, rest.2), "the press has been made and no time has gone by: the pill is as wide as it was");
    later(cx, handle, EXPAND.mul_f32(0.2));
    let early = at(cx, handle, "side-filter").2;
    assert!(early > rest.2 + 1.0, "a fifth of the time on it is part of the way: {early} of {}", rest.2);
    later(cx, handle, EXPAND.mul_f32(0.2));
    let middle = at(cx, handle, "side-filter").2;
    assert!(middle >= early, "and it does not go back: {early} then {middle}");
    later(cx, handle, EXPAND * 2);
    let wide = at(cx, handle, "side-filter");
    assert!(wide.2 > middle && wide.2 > rest.2, "when the time is out it has taken the room of the foot: {wide:?} from {rest:?}");
    let plus = at(cx, handle, "new-tab");
    assert!(wide.0 + wide.2 <= plus.0 + 0.5, "and still ends before the button of a new tab, which it does not cover: {wide:?} {plus:?}");
    assert!(near(at(cx, handle, "side-eye").0, funnel.0), "the funnel does not move while the pill widens");
    cx.simulate_keystrokes(handle, "escape");
    later(cx, handle, EXPAND * 2);
    assert!(near(at(cx, handle, "side-filter").2, rest.2), "Escape gives the keyboard away, and a pill with nothing in it is short again");
}

#[gpui_kit::test]
fn the_cross_is_there_while_words_are_in_the_field_and_a_press_on_it_takes_them_back(cx: &mut TestAppContext) {
    let (_guard, handle, view, _clock) = six(cx);
    assert!(spots(cx, handle, "side-filter-clear").is_empty(), "nothing typed, nothing to take back");
    type_in_the_pill(cx, handle, "beta");
    assert_eq!(typed(cx, &view), "beta");
    assert_eq!(spots(cx, handle, "side-filter-clear").len(), 1, "the cross is there while words are");
    click(cx, handle, "side-", "side-filter-clear");
    later(cx, handle, Duration::ZERO);
    assert_eq!(typed(cx, &view), "", "a press on it takes the words back");
    assert!(spots(cx, handle, "side-filter-clear").is_empty(), "and the cross goes");
    type_in_the_pill(cx, handle, "loose");
    assert_eq!(typed(cx, &view), "loose");
    cx.simulate_keystrokes(handle, "escape");
    later(cx, handle, Duration::ZERO);
    assert_eq!(typed(cx, &view), "", "Escape in the field does the same");
}

#[gpui_kit::test]
fn the_pill_stays_wide_while_there_are_words_in_it_and_the_funnel_in_it_still_turns_the_view(cx: &mut TestAppContext) {
    let (_guard, handle, view, _clock) = six(cx);
    later(cx, handle, EXPAND * 2);
    let rest = at(cx, handle, "side-filter").2;
    type_in_the_pill(cx, handle, "beta");
    cx.update_window(handle, |_, window, cx| view.update(cx, |ws, cx| ws.focus_current(window, cx))).expect("the window is open");
    later(cx, handle, EXPAND * 2);
    assert!(at(cx, handle, "side-filter").2 > rest, "the keyboard is back in the pane and the words are in the field: the pill stays wide");
    click(cx, handle, "side-", "side-eye");
    later(cx, handle, EXPAND * 2);
    assert!(cx.update(|cx| view.read(cx).sidebar.activity), "the funnel in the pill is still the one that turns the view");
    assert_eq!(typed(cx, &view), "beta", "and the words are where they were");
}
