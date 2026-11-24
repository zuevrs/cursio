//! A tab that is carried stays with the row it was taken from (b3337, Rex Beta's rubber band, `tabs::band`): the chip that follows the pointer along the strip, and the pill that follows a
//! row down the list, go where the pointer goes while it is in the row, and past either end go on by the pull of the band and never more than sixty points out. What is read is where
//! the window painted the carried picture with the pointer put a long way out of the row. A drag's picture begins at the pointer less the point where the tab was taken, so the place
//! a picture stands at is that, and what the test window draws it at is only what the band took off.

use crate::tabs::TabGhost;
use crate::tabs::band::{MOST, Reach, pulled};
use crate::theme::{Appearance, Theme};
use crate::workspace::popover_kit::{spots, window};
use crate::workspace::tab_hook::{HookGhost, Says};
use gpui_kit::test::TestWindowExt as _;
use gpui_kit::{AnyWindowHandle, AppContext as _, Modifiers, MouseMoveEvent, SharedString, TestAppContext, point, px};
use std::{cell::RefCell, rc::Rc};

/// How far a place that a probe read may be from the one worked out, in points.
const WITHIN: f32 = 1.5;

/// The pointer is at this point of the window, and a frame is drawn.
fn pointer_at(cx: &mut TestAppContext, handle: AnyWindowHandle, (x, y): (f32, f32)) {
    cx.update_window(handle, |_, window, cx| {
        let _ = window.dispatch_event(
            gpui_kit::PlatformInput::MouseMove(MouseMoveEvent { position: point(px(x), px(y)), pressed_button: None, modifiers: Modifiers::default() }),
            cx,
        );
        window.render_frame(cx);
    })
    .expect("the window is open");
}

/// The strip of the tests: 100 to 500 across, 0 to 40 down. The chip is taken at (12, 14) of its own box.
const STRIP: (f32, f32, f32, f32) = (100.0, 0.0, 400.0, 40.0);
const GRAB: (f32, f32) = (12.0, 14.0);

/// A chip carried from the strip with the pointer at `at` for each of `pointers` (along the strip, at the strip's middle height): its box in the window, as it would stand in a drag.
fn chips_carried(cx: &mut TestAppContext, pointers: &[f32]) -> Vec<[f32; 4]> {
    let strip = Reach::of_row(STRIP.0, STRIP.1, STRIP.2, STRIP.3);
    let (_guard, handle, _view) = window(cx, move |_, _| {
        TabGhost::new(SharedString::from("a tab"), Theme::new(Appearance::Dark)).of_chip(30.0).held_in(move || strip, point(px(GRAB.0), px(GRAB.1)))
    });
    pointers
        .iter()
        .map(|along| {
            pointer_at(cx, handle, (*along, 20.0));
            let at = spots(cx, handle, "tab-ghost").get("tab-ghost").copied().expect("the carried chip is drawn");
            // The drag's root stands at the pointer less where the chip was taken; the test window's root stands at its own corner, so the root's place is added.
            [along - GRAB.0 + at[0], 20.0 - GRAB.1 + at[1], at[2], at[3]]
        })
        .collect()
}

#[gpui_kit::test]
fn a_chip_carried_inside_the_strip_is_where_the_pointer_has_it(cx: &mut TestAppContext) {
    // MENDED to the new fact (found by the lane's tests on 2026-11-24): the chip that the test window draws is 200 wide, so a chip carried to 380 has its far edge at 568, past the strip's end at 500,
    // and the band holds it there; the last pointer is 310, where the whole chip is still inside (310 - 12 + 200 = 498).
    let at = chips_carried(cx, &[150.0, 300.0, 310.0]);
    for (chip, pointer) in at.iter().zip([150.0, 300.0, 310.0]) {
        assert!((chip[0] - (pointer - GRAB.0)).abs() <= WITHIN, "the pointer at {pointer} has the chip's left at {}: {chip:?}", pointer - GRAB.0);
        assert!(chip[0] + chip[2] <= STRIP.0 + STRIP.2, "and the chip is inside the strip: {chip:?}");
    }
}

#[gpui_kit::test]
fn a_chip_carried_past_the_end_of_the_strip_goes_on_by_the_band_and_never_more_than_sixty_out(cx: &mut TestAppContext) {
    let end = STRIP.0 + STRIP.2;
    let pointers = [400.0, 480.0, 560.0, 700.0, 1200.0, 6000.0];
    let at = chips_carried(cx, &pointers);
    let mut last = f32::NEG_INFINITY;
    for (chip, pointer) in at.iter().zip(pointers) {
        let right = chip[0] + chip[2];
        // What the pointer asks for is the chip's far edge at `pointer - grab + width`; the band holds it to the end of the strip, and the pull is what the exponential says of the rest.
        let asked = pointer - GRAB.0 + chip[2];
        let expected = if asked > end { end + pulled(asked - end) } else { asked };
        assert!((right - expected).abs() <= WITHIN, "the pointer at {pointer}: the chip's far edge is at {right}, the band says {expected}: {chip:?}");
        assert!(right <= end + MOST + WITHIN, "{pointer} points along, the chip is no more than {MOST} out of the strip: {right}");
        assert!(right >= last - WITHIN, "a pointer that goes on never has the chip come back: {last} then {right}");
        last = right;
    }
    assert!(last > end + 50.0, "a pointer far away has the chip almost all of the way out ({}): {last}", MOST);
}

#[gpui_kit::test]
fn a_chip_carried_past_the_start_of_the_strip_is_held_as_at_the_end(cx: &mut TestAppContext) {
    let pointers = [200.0, 90.0, 20.0, -400.0, -9000.0];
    let at = chips_carried(cx, &pointers);
    for (chip, pointer) in at.iter().zip(pointers) {
        let asked = pointer - GRAB.0;
        let expected = if asked < STRIP.0 { STRIP.0 - pulled(STRIP.0 - asked) } else { asked };
        assert!((chip[0] - expected).abs() <= WITHIN, "the pointer at {pointer}: the chip's left is at {}, the band says {expected}", chip[0]);
        assert!(chip[0] >= STRIP.0 - MOST - WITHIN, "{pointer} points along, the chip is no more than {MOST} before the strip: {}", chip[0]);
    }
}

#[gpui_kit::test]
fn a_chip_carried_far_above_or_below_the_strip_is_held_across_it_as_along_it(cx: &mut TestAppContext) {
    let strip = Reach::of_row(STRIP.0, STRIP.1, STRIP.2, STRIP.3);
    let (_guard, handle, _view) = window(cx, move |_, _| {
        TabGhost::new(SharedString::from("a tab"), Theme::new(Appearance::Dark)).of_chip(30.0).held_in(move || strip, point(px(GRAB.0), px(GRAB.1)))
    });
    for across in [900.0, -900.0] {
        pointer_at(cx, handle, (300.0, across));
        let at = spots(cx, handle, "tab-ghost")["tab-ghost"];
        // The ghost is lifted two points above the bar (`TabGhost`), which is not the band's.
        let top = across - GRAB.1 + at[1] + 2.0;
        // The chip is 30 tall in a strip 40 tall: its top is let go from 0 to 10, and beyond that by the band.
        let (least, most) = (STRIP.1, STRIP.1 + STRIP.3 - at[3]);
        assert!(top <= most + MOST + WITHIN && top >= least - MOST - WITHIN, "the pointer at {across}: the chip's top is {top}, no more than {MOST} out of {least} to {most}");
    }
}

/// A pill carried down the list with the pointer at `pointers` (along and across, in the window): where its near corner stands, as the drag's picture would put it.
fn pills_carried(cx: &mut TestAppContext, pointers: &[(f32, f32)]) -> Vec<(f32, f32)> {
    let list = Reach::of_row(0.0, 100.0, 260.0, 600.0);
    let grab = (20.0, 12.0);
    let (_guard, handle, _view) = window(cx, move |_, _| {
        HookGhost::new(SharedString::from("a tab"), Theme::new(Appearance::Dark), grab, Rc::new(RefCell::new(Says::default()))).held(list)
    });
    pointers
        .iter()
        .map(|(x, y)| {
            pointer_at(cx, handle, (*x, *y));
            let at = spots(cx, handle, "side-ghost-").values().next().copied().expect("the pill is drawn");
            // The pill is put at the lower right of the pointer: 16 across and 14 down from it. What the test window draws is that, and what the band took off, at its own corner.
            (x - grab.0 + at[0], y - grab.1 + at[1])
        })
        .collect()
}

#[gpui_kit::test]
fn a_row_carried_down_the_list_is_where_the_pointer_has_it_inside_the_list_and_held_past_its_foot(cx: &mut TestAppContext) {
    let foot = 100.0 + 600.0;
    let pointers = [(60.0, 300.0), (60.0, 650.0), (60.0, 800.0), (60.0, 1500.0), (60.0, 9000.0)];
    let corners = pills_carried(cx, &pointers);
    for ((_, y), (_, top)) in pointers.iter().zip(&corners) {
        let asked = y + 14.0;
        let expected = if asked > foot { foot + pulled(asked - foot) } else { asked };
        assert!((top - expected).abs() <= WITHIN, "the pointer at {y}: the pill's top is {top}, the band says {expected}");
        assert!(*top <= foot + MOST + WITHIN, "{y} points down, the pill is no more than {MOST} below the list: {top}");
    }
    // Along the list it is held as down it: the pointer far to the right (over the panes) has the pill's near corner no more than sixty out of the list's width.
    let across = pills_carried(cx, &[(40.0, 300.0), (900.0, 300.0), (7000.0, 300.0)]);
    assert!((across[0].0 - (40.0 + 16.0)).abs() <= WITHIN, "inside the list the pill is at the lower right of the pointer: {:?}", across[0]);
    assert!(across[1].0 > 260.0 && across[1].0 <= 260.0 + MOST + WITHIN, "far to the right it is held by the band: {:?}", across[1]);
    assert!(across[2].0 <= 260.0 + MOST + WITHIN, "and further it goes no further: {:?}", across[2]);
}

#[gpui_kit::test]
fn a_pill_that_is_not_held_goes_where_the_pointer_goes_as_it_always_did(cx: &mut TestAppContext) {
    let (_guard, handle, _view) = window(cx, |_, _| {
        HookGhost::new(SharedString::from("a tab"), Theme::new(Appearance::Dark), (20.0, 12.0), Rc::new(RefCell::new(Says::default())))
    });
    pointer_at(cx, handle, (9000.0, 9000.0));
    let at = spots(cx, handle, "side-ghost-").values().next().copied().expect("the pill is drawn");
    assert!((at[0] - 36.0).abs() <= WITHIN && (at[1] - 26.0).abs() <= WITHIN, "a free pill is 16 across and 14 down from the root of the drag, wherever the pointer is: {at:?}");
}
