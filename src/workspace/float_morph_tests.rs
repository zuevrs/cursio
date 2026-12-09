//! A pane that comes out of its tile, folds into its chip or opens out of it is one card on its way (`float/morph.rs`). While it moves the pane has neither its frame nor its chip, the card
//! stands for it from the box it set out from, and when its time is over the frame or the chip stands where the card ended.
//!
//! GPUI's test window with the motion clock pinned and moved by what a test advances it by, and with the card asked for (`Floats::morphs_asked`): a window test sees a move as it ends unless it
//! asks, because most of them read the frame or the chip in the frame after the pane changed its place. Where the system asks for less motion the pane changes its place at once, with the card
//! asked for or not. What the card looks like in the real window is read from the pictures of the zone, and the numbers of its movement are pinned by the tests of `float/morph.rs`.

use super::float::morph::MORPH;
use super::float_minimize_tests::{names, sized};
use super::float_window_tests::{Scene, open, run};
use super::*;
use crate::testkit::steps::{motion, wait};
use gpui_kit::test::TestWindowExt as _;
use gpui_kit::{AnyWindowHandle, TestAppContext};

/// A window 1000 points wide with the tabs `[1, 2, 3]` and `[4]`, drawn once. The caller has pinned the motion clock.
fn window_of_three(cx: &mut TestAppContext) -> Scene {
    let scene = open(cx, &[&[1, 2, 3], &[4]]);
    sized(cx, scene.1, 1000.0);
    scene
}

/// From now on the window sees what changes its place as a card on its way: the frame that this draws is the one that the next change is set beside.
fn ask_for_cards(cx: &mut TestAppContext, scene: &Scene) {
    run(cx, scene.1, &scene.2, |ws, _, _| ws.float.morphs_asked = true);
}

/// A change made in the window and nothing after it: the clock stays where it was, so that the frame that begins the card and the frames that the test reads are of one moment. `run` of the
/// other tests moves the clock by 600 ms after the change, which is longer than a card lasts (`MORPH.time`), so a card is over by the time such a test reads it.
fn change<R>(cx: &mut TestAppContext, scene: &Scene, f: impl FnOnce(&mut Workspace, &mut Window, &mut Context<Workspace>) -> R) -> R {
    cx.update_window(scene.1, |_, window, cx| scene.2.update(cx, |ws, cx| f(ws, window, cx))).expect("the window is open")
}

/// Time passes for a card to end, and the window draws a frame.
fn let_the_card_end(cx: &mut TestAppContext, handle: AnyWindowHandle) {
    wait(cx, MORPH.time + std::time::Duration::from_millis(50));
    cx.update_window(handle, |_, window, cx| window.render_frame(cx)).expect("the window is open");
}

fn has(seen: &[String], name: &str) -> bool {
    seen.iter().any(|one| one == name)
}

#[gpui_kit::test]
fn a_pane_popped_out_is_a_card_that_comes_out_of_its_tile_and_the_float_stands_when_its_time_is_over(cx: &mut TestAppContext) {
    let _clock = crate::widgets::step_clock_in_test();
    let scene = window_of_three(cx);
    ask_for_cards(cx, &scene);
    change(cx, &scene, |ws, window, cx| {
        ws.tabs[0].focused = 2;
        assert!(ws.pop_out(2, window, cx));
    });
    let seen = names(cx, scene.1);
    assert!(has(&seen, "float-morph-2"), "a card is on its way out of the tile: {seen:?}");
    assert!(!has(&seen, "float-2"), "the frame is not drawn for as long as the card is: {seen:?}");
    // DELETED (rule 8, a pin of look): the first frame of the card is as large as the tile's box. It is: the outer edge of the card's ring lies on the outer edge of the tile's frame, pixel for pixel
    // (a probe reads the padding box of what it names, one point in at each side, which looked like a card two points smaller). What differs in that first frame is the line: the tile's keyboard
    // line is two points wide and the card's ring is one. The numbers of its movement are pinned by the tests of `float/morph.rs`.
    let_the_card_end(cx, scene.1);
    let seen = names(cx, scene.1);
    assert!(has(&seen, "float-2") && !has(&seen, "float-morph-2"), "the card is over and the frame stands: {seen:?}");
}

#[gpui_kit::test]
fn a_float_put_away_is_a_card_that_folds_into_its_chip_and_the_chip_stands_when_its_time_is_over(cx: &mut TestAppContext) {
    let _clock = crate::widgets::step_clock_in_test();
    let scene = window_of_three(cx);
    run(cx, scene.1, &scene.2, |ws, window, cx| assert!(ws.pop_out(2, window, cx)));
    ask_for_cards(cx, &scene);
    change(cx, &scene, |ws, window, cx| assert!(ws.minimize_float(2, window, cx)));
    let seen = names(cx, scene.1);
    assert!(has(&seen, "float-morph-2"), "a card is on its way into the chip: {seen:?}");
    assert!(!has(&seen, "float-2") && !has(&seen, "float-chip-2"), "neither the frame nor the chip is drawn for as long as the card is: {seen:?}");
    let_the_card_end(cx, scene.1);
    let seen = names(cx, scene.1);
    assert!(has(&seen, "float-chip-2") && !has(&seen, "float-morph-2") && !has(&seen, "float-2"), "the card is over and the chip stands: {seen:?}");
}

#[gpui_kit::test]
fn a_chip_that_is_pressed_is_a_card_that_opens_out_to_its_float_and_the_float_stands_when_its_time_is_over(cx: &mut TestAppContext) {
    let _clock = crate::widgets::step_clock_in_test();
    let scene = window_of_three(cx);
    run(cx, scene.1, &scene.2, |ws, window, cx| {
        assert!(ws.pop_out(2, window, cx));
        assert!(ws.minimize_float(2, window, cx));
    });
    ask_for_cards(cx, &scene);
    assert!(has(&names(cx, scene.1), "float-chip-2"), "the chip stands where the card is to set out from");
    change(cx, &scene, |ws, window, cx| assert!(ws.restore_float(2, window, cx)));
    let seen = names(cx, scene.1);
    assert!(has(&seen, "float-morph-2"), "a card is on its way out of the chip: {seen:?}");
    assert!(!has(&seen, "float-2") && !has(&seen, "float-chip-2"), "neither the frame nor the chip is drawn for as long as the card is: {seen:?}");
    let_the_card_end(cx, scene.1);
    let seen = names(cx, scene.1);
    assert!(has(&seen, "float-2") && !has(&seen, "float-morph-2") && !has(&seen, "float-chip-2"), "the card is over and the float stands: {seen:?}");
}

#[gpui_kit::test]
fn a_window_that_has_not_asked_for_cards_sees_a_pane_where_it_goes_at_once(cx: &mut TestAppContext) {
    let _clock = crate::widgets::step_clock_in_test();
    let scene = window_of_three(cx);
    run(cx, scene.1, &scene.2, |ws, window, cx| assert!(ws.pop_out(2, window, cx)));
    let seen = names(cx, scene.1);
    assert!(has(&seen, "float-2") && !has(&seen, "float-morph-2"), "the frame is there in the frame after the pop out, which is what the other tests of the float read: {seen:?}");
}

#[gpui_kit::test]
fn where_the_system_asks_for_less_motion_a_pane_changes_its_place_at_once(cx: &mut TestAppContext) {
    let _clock = crate::widgets::step_clock_in_test();
    let scene = window_of_three(cx);
    ask_for_cards(cx, &scene);
    assert!(motion(cx, false), "motion is turned off");
    run(cx, scene.1, &scene.2, |ws, window, cx| assert!(ws.pop_out(2, window, cx)));
    let seen = names(cx, scene.1);
    assert!(has(&seen, "float-2") && !has(&seen, "float-morph-2"), "no card where less motion is asked for: {seen:?}");
    run(cx, scene.1, &scene.2, |ws, window, cx| assert!(ws.minimize_float(2, window, cx)));
    let seen = names(cx, scene.1);
    assert!(has(&seen, "float-chip-2") && !has(&seen, "float-morph-2"), "and the chip is there at once: {seen:?}");
    assert!(motion(cx, true), "motion is given back");
}
