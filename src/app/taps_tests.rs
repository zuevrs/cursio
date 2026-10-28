//! A modifier tapped twice, through a real window (k6 of `build83_keys_layer`). The window is the one of `prefix_tests`: the app's own keys bound as the
//! app binds them, a pane that is told what reaches the program in it, and a workspace that is told what command ran. A tap is what GPUI tells a
//! window when a modifier is let go alone: a key named for the modifier, and `simulate_keystrokes` says it as `shift` or `cmd`. The clock is stepped by
//! hand, so 300 ms is `advance_clock` and never a sleep.
//!
//! The claim is the user's: a command that has a double tap runs on two taps of that modifier within 300 ms with no other key between, in a terminal
//! pane and out of one, the press that is the second tap goes to nobody, a key between (or a late tap) is no double tap, a command that has no
//! double tap costs nothing, and the page that records a key is not run over by it.

use super::prefix_tests::{keys_with, open};
use super::*;
use crate::keymap::listen;
use gpui_kit::TestAppContext;
use std::time::Duration;

fn ms(millis: u64) {
    widgets::advance_clock(Duration::from_millis(millis));
}

fn doubles() -> config::KeysConfig {
    keys_with(
        None,
        &[("new-tab", &["cmd-t", "double-cmd"]), ("zoom-pane", &["double-shift"]), ("split-right", &["double-alt"]), ("next-tab", &["double-ctrl"])],
    )
}

#[gpui_kit::test]
fn two_taps_of_a_modifier_run_the_command_that_has_the_double_tap(cx: &mut TestAppContext) {
    let _guard = crate::probe::lock_window();
    let _clock = widgets::step_clock_in_test();
    let one = open(cx, &doubles(), "Terminal");
    one.press(cx, "shift");
    assert!(one.ran().is_empty(), "one tap is half a double tap");
    ms(120);
    one.press(cx, "shift");
    assert_eq!(one.ran(), ["zoom pane"]);
    for (keys, command) in [("cmd cmd", "new tab"), ("alt alt", "split right"), ("ctrl ctrl", "next tab")] {
        ms(1000);
        one.press(cx, keys);
        assert_eq!(one.ran().last().map(String::as_str), Some(command), "{keys}");
    }
    assert_eq!(one.ran().len(), 4, "each double tap ran once: {:?}", one.ran());
}

#[gpui_kit::test]
fn the_second_tap_is_in_time_at_299_ms_and_late_at_301_and_a_late_one_is_the_first_of_the_next(cx: &mut TestAppContext) {
    let _guard = crate::probe::lock_window();
    let _clock = widgets::step_clock_in_test();
    let one = open(cx, &doubles(), "Terminal");
    one.press(cx, "shift");
    ms(299);
    one.press(cx, "shift");
    assert_eq!(one.ran(), ["zoom pane"], "299 ms is in time");
    ms(2000);
    one.press(cx, "shift");
    ms(301);
    one.press(cx, "shift");
    assert_eq!(one.ran(), ["zoom pane"], "301 ms is late: nothing more ran");
    ms(100);
    one.press(cx, "shift");
    assert_eq!(one.ran(), ["zoom pane", "zoom pane"], "the late tap was the first of a new one, and this is its second");
}

#[gpui_kit::test]
fn a_key_between_the_taps_or_another_modifier_is_no_double_tap(cx: &mut TestAppContext) {
    let _guard = crate::probe::lock_window();
    let _clock = widgets::step_clock_in_test();
    let one = open(cx, &doubles(), "Terminal");
    one.press(cx, "shift");
    ms(50);
    one.press(cx, "a");
    ms(50);
    one.press(cx, "shift");
    assert!(one.ran().is_empty(), "a key between the taps: {:?}", one.ran());
    // The test window is told a tap as a key down, which the program also logs; what matters is that the key between them was the program's, as ever.
    assert!(one.program().contains(&"a".to_string()), "and the key was the program's, as ever: {:?}", one.program());
    ms(1000);
    one.press(cx, "shift");
    ms(50);
    one.press(cx, "alt");
    assert!(one.ran().is_empty(), "two different modifiers are no double tap");
    ms(50);
    one.press(cx, "alt");
    assert_eq!(one.ran(), ["split right"], "but the second Option is the second tap of Option, which began at the first");
}

#[gpui_kit::test]
fn a_double_tap_is_heard_in_a_terminal_pane_and_out_of_one(cx: &mut TestAppContext) {
    let _guard = crate::probe::lock_window();
    let _clock = widgets::step_clock_in_test();
    for context in ["Terminal", "Workspace"] {
        let one = open(cx, &doubles(), context);
        one.press(cx, "shift shift");
        assert_eq!(one.ran(), ["zoom pane"], "{context}");
    }
}

#[gpui_kit::test]
fn a_chord_of_the_modifier_is_still_a_chord_and_a_tap_before_it_is_not_a_tap_of_it(cx: &mut TestAppContext) {
    let _guard = crate::probe::lock_window();
    let _clock = widgets::step_clock_in_test();
    let one = open(cx, &doubles(), "Terminal");
    one.press(cx, "cmd");
    ms(50);
    one.press(cx, "cmd-t");
    assert_eq!(one.ran(), ["new tab"], "the chord ran its command, and a double tap did not come of it");
    ms(50);
    one.press(cx, "cmd");
    assert_eq!(one.ran(), ["new tab"], "the tap before the chord is gone: this is a first tap");
}

#[gpui_kit::test]
fn with_no_double_tap_set_a_modifier_tapped_twice_is_what_it_was(cx: &mut TestAppContext) {
    let _guard = crate::probe::lock_window();
    let _clock = widgets::step_clock_in_test();
    let one = open(cx, &keys_with(None, &[]), "Terminal");
    one.press(cx, "shift shift cmd cmd alt alt ctrl ctrl");
    assert!(one.ran().is_empty());
}

#[gpui_kit::test]
fn the_keys_bound_again_do_not_make_a_double_tap_run_twice(cx: &mut TestAppContext) {
    let _guard = crate::probe::lock_window();
    let _clock = widgets::step_clock_in_test();
    let one = open(cx, &doubles(), "Terminal");
    cx.update(|cx| {
        bind_keys_with(cx, &doubles());
        bind_keys_with(cx, &doubles());
    });
    one.press(cx, "shift shift");
    assert_eq!(one.ran(), ["zoom pane"], "one interceptor, however often the keys were bound");
}

#[gpui_kit::test]
fn a_double_tap_ends_the_wait_for_the_key_after_the_prefix(cx: &mut TestAppContext) {
    let _guard = crate::probe::lock_window();
    let _clock = widgets::step_clock_in_test();
    let one = open(cx, &keys_with(Some("ctrl-b"), &[("zoom-pane", &["double-shift"])]), "Terminal");
    one.press(cx, "ctrl-b");
    assert!(listen::hint(one.handle).is_some());
    one.press(cx, "shift shift");
    assert_eq!(one.ran(), ["zoom pane"]);
    assert!(listen::hint(one.handle).is_none(), "another command ran, so the wait is over");
    one.press(cx, "c");
    assert_eq!(one.program().last().map(String::as_str), Some("c"), "and the next key is the program's, not a choice after the prefix: {:?}", one.program());
    assert!(!one.program().contains(&"ctrl-b".to_string()), "the prefix was not typed: {:?}", one.program());
}

#[gpui_kit::test]
fn a_window_that_records_a_key_is_not_run_over_by_the_double_tap_it_hears(cx: &mut TestAppContext) {
    let _guard = crate::probe::lock_window();
    let _clock = widgets::step_clock_in_test();
    let one = open(cx, &doubles(), "Terminal");
    let hold = listen::hold(one.handle);
    one.press(cx, "shift shift");
    assert!(one.ran().is_empty(), "the page that records hears the taps, and the command does not run");
    drop(hold);
    ms(1000);
    one.press(cx, "shift shift");
    assert_eq!(one.ran(), ["zoom pane"], "once the recording is over the double tap is the command's again");
}

#[gpui_kit::test]
fn a_window_that_is_held_twice_is_listened_to_again_only_when_both_are_let_go(cx: &mut TestAppContext) {
    let _guard = crate::probe::lock_window();
    let _clock = widgets::step_clock_in_test();
    let one = open(cx, &doubles(), "Terminal");
    let (first, second) = (listen::hold(one.handle), listen::hold(one.handle));
    drop(first);
    one.press(cx, "shift shift");
    assert!(one.ran().is_empty(), "one hold is still on");
    drop(second);
    ms(1000);
    one.press(cx, "shift shift");
    assert_eq!(one.ran(), ["zoom pane"]);
}
