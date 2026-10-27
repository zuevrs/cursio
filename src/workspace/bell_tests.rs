//! The bell's flash in t5 (`build65_tabs_park_splits_dnd`): a pane is lit for half a second, Tern's number (it was 300 ms).

use super::door_tests::{quiet_workspace, tab_of};
use super::popover_kit::window;
use super::*;
use gpui_kit::TestAppContext;
use std::time::Duration;

#[test]
fn the_bell_lights_a_pane_for_half_a_second() {
    assert_eq!(FLASH, Duration::from_millis(500));
    assert_eq!(FLASH, glide::BELL);
}

#[gpui_kit::test]
fn a_pane_that_rang_is_lit_at_four_hundred_milliseconds_and_not_at_six_hundred(cx: &mut TestAppContext) {
    let (_guard, handle, view) = window(cx, |window, cx| {
        let mut ws = quiet_workspace(window, cx);
        tab_of(&mut ws, &[1], "bell", window, cx);
        ws
    });
    cx.update_window(handle, |_, _, cx| view.update(cx, |ws, cx| ws.flash(1, cx))).expect("the window is open");
    let lit = |cx: &mut TestAppContext| cx.update(|cx| view.read(cx).panes[&1].flash.is_some());
    assert!(lit(cx), "the bell lights the pane at once");
    cx.executor().advance_clock(Duration::from_millis(400));
    cx.run_until_parked();
    assert!(lit(cx), "at 400 ms it is still lit: at 300 ms it used to go out");
    cx.executor().advance_clock(Duration::from_millis(200));
    cx.run_until_parked();
    assert!(!lit(cx), "at 600 ms it is out");
}
