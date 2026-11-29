//! The card of a tab of the strip hangs from the chip and not from the pointer (b3989, `strip_card.rs`). GPUI set it a point under the pointer, which rests on the middle of the chip, so its top
//! edge crossed the lower half of the labels of the chips beside. A window of GPUI's test platform is asked where the card stands: under the chip that the pointer rests on (over it where the strip
//! stands at the window's foot), gone while the pointer is on the chip beside, in place of which the card of that chip comes, and kept while the pointer is on the card itself, which is what
//! lets a link in it be clicked.
//!
//! A probe writes where a box stands in whole points, so a place is read to within a point and a half.

use super::door_tests::{quiet_workspace, tab_of};
use super::popover_kit::window;
use super::tab_menu_card_tests::{center_of, move_to, render_frame};
use super::*;
use crate::config::{StripAt, TabsLayout};
use crate::probe;
use gpui_kit::{AnyWindowHandle, TestAppContext};
use std::time::Duration;

/// How far a place that a probe read may be from the one worked out, in points.
const WITHIN: f32 = 1.5;

/// Numbers that no other test gives a pane.
const FIRST: PaneId = 9700;

/// A window with six tabs in a strip at the top or at the foot, the second in front.
fn open(cx: &mut TestAppContext, at: StripAt) -> (probe::WindowGuard, AnyWindowHandle) {
    let (guard, handle, _) = window(cx, |window, cx| {
        let mut ws = quiet_workspace(window, cx);
        ws.config.tabs = TabsLayout::Horizontal;
        ws.config.strip_at = at;
        for n in 0..5 {
            tab_of(&mut ws, &[FIRST + n], &format!("tab {n}"), window, cx);
        }
        ws.active = 1;
        ws
    });
    render_frame(handle, cx);
    (guard, handle)
}

/// Time passes, past the delay of a card.
fn wait(handle: AnyWindowHandle, millis: u64, cx: &mut TestAppContext) {
    cx.executor().advance_clock(Duration::from_millis(millis));
    crate::widgets::advance_clock(Duration::from_millis(millis));
    cx.run_until_parked();
    render_frame(handle, cx);
}

/// The pointer goes to the middle of `name` and rests there past the delay of a card.
fn rest_on(handle: AnyWindowHandle, name: &str, cx: &mut TestAppContext) {
    move_to(handle, center_of(name), cx);
    wait(handle, 600, cx);
}

/// The head and the foot of a box that a probe wrote.
fn edges(name: &str) -> (f32, f32) {
    let (_, head, _, height, ..) = probe::drawn_of(name).unwrap_or_else(|| panic!("{name} is not drawn; seen:\n{}", probe::all()));
    (head, head + height)
}

#[gpui_kit::test]
fn the_card_of_a_tab_of_the_strip_begins_under_its_chip_and_not_across_the_chips_beside(cx: &mut TestAppContext) {
    let (_guard, handle) = open(cx, StripAt::Top);
    rest_on(handle, "tab-3", cx);
    let (_, foot_of_chip) = edges("tab-3");
    let (head_of_card, _) = edges("tab-card-3");
    assert!(head_of_card >= foot_of_chip - WITHIN, "the card begins at {head_of_card}, over the foot of its chip at {foot_of_chip}");
}

#[gpui_kit::test]
fn the_card_of_a_tab_of_a_strip_at_the_foot_ends_over_its_chip(cx: &mut TestAppContext) {
    let (_guard, handle) = open(cx, StripAt::Bottom);
    rest_on(handle, "tab-3", cx);
    let (head_of_chip, _) = edges("tab-3");
    let (_, foot_of_card) = edges("tab-card-3");
    assert!(foot_of_card <= head_of_chip + WITHIN, "the card ends at {foot_of_card}, under the head of its chip at {head_of_chip}");
}

#[gpui_kit::test]
fn the_card_gives_way_to_the_card_of_the_chip_that_the_pointer_goes_to(cx: &mut TestAppContext) {
    let (_guard, handle) = open(cx, StripAt::Top);
    rest_on(handle, "tab-2", cx);
    assert!(probe::drawn_of("tab-card-2").is_some(), "the card of the chip at rest is up");
    move_to(handle, center_of("tab-3"), cx);
    assert!(probe::drawn_of("tab-card-2").is_none(), "the card of tab-2 is still up over tab-3, where the pointer is");
    wait(handle, 600, cx);
    assert!(probe::drawn_of("tab-card-3").is_some(), "the card of the chip that the pointer rests on comes");
    assert!(probe::drawn_of("tab-card-2").is_none());
}

#[gpui_kit::test]
fn the_card_stays_while_the_pointer_is_on_it(cx: &mut TestAppContext) {
    let (_guard, handle) = open(cx, StripAt::Top);
    rest_on(handle, "tab-2", cx);
    move_to(handle, center_of("tab-card-2"), cx);
    wait(handle, 900, cx);
    assert!(probe::drawn_of("tab-card-2").is_some(), "the card went while the pointer was on it");
}

/// More tabs than the strip holds, scrolled into the middle of them: GPUI keeps the box of each chip where the strip laid it out and the scroll moves what is drawn, so the chip that the
/// pointer rests on is not inside the box that was kept for it, and the card, which gave way to the chip beside, never came (found by `card_row_said_gui` at seven tabs in 1320 points).
#[gpui_kit::test]
fn the_card_of_a_chip_of_a_strip_that_is_scrolled_comes_for_the_chip_that_the_pointer_rests_on(cx: &mut TestAppContext) {
    let (_guard, handle, view) = window(cx, |window, cx| {
        let mut ws = quiet_workspace(window, cx);
        ws.config.tabs = TabsLayout::Horizontal;
        for n in 0..30 {
            tab_of(&mut ws, &[FIRST + n], &format!("tab {n}"), window, cx);
        }
        ws.active = 29;
        ws
    });
    render_frame(handle, cx);
    cx.update(|cx| {
        view.update(cx, |ws, cx| {
            ws.tab_scroll.set_offset(gpui_kit::point(gpui_kit::px(-600.0), gpui_kit::px(0.0)));
            cx.notify();
        })
    });
    wait(handle, 600, cx);
    wait(handle, 600, cx);
    let (scrolled, strip) = view.read_with(cx, |ws, _| (f32::from(ws.tab_scroll.offset().x), ws.tab_scroll.bounds()));
    assert!(scrolled <= -100.0, "the strip stands scrolled ({scrolled})");
    // The chip that is drawn nearest the middle of what the strip shows. Mended to the new fact (the capsule-size pack, rule 8): the middle may fall in the gap between two chips (it does in a
    // window of this width now that the chips are 30 high and the strip is laid out again), where no chip's box holds it, so the test takes the chip whose own middle is the nearest.
    let middle = f32::from(strip.center().x);
    let name = (0..30)
        .map(|n| format!("tab-{n}"))
        .filter_map(|name| probe::drawn_of(&name).map(|(x, _, width, ..)| (name, (x + width / 2.0 - middle).abs())))
        .min_by(|a, b| a.1.total_cmp(&b.1))
        .map(|(name, _)| name)
        .unwrap_or_else(|| panic!("no chip is drawn in the strip ({middle} is its middle); seen:\n{}", probe::all()));
    let card = name.replacen("tab-", "tab-card-", 1);
    rest_on(handle, &name, cx);
    assert!(probe::drawn_of(&card).is_some(), "the strip is scrolled by {scrolled} and the pointer rests on {name}, and {card} is not up; seen:\n{}", probe::all());
}
