//! Two or three chords one after another, through a real window (k1 of `build184`). The window and the pane are those of `prefix_tests`: the app's own keys
//! bound as the app binds them, a pane that is told every key that reaches the program in it, and a workspace that is told every command that ran. The
//! clock is stepped by hand (`advance_clock`, and `listen::settle` for what a timer does in a real run), never slept on.
//!
//! The claim is the user's: a sequence in the file runs its command and the program in the pane hears none of its chords; a chord that is the start of
//! a sequence and a command of its own still does what it did when nothing follows it; and no key is lost, whatever comes after the first chord.

use super::prefix_tests::{keys_with, open};
use super::*;
use crate::keymap::listen;
use gpui_kit::TestAppContext;
use std::time::Duration;

/// Two sequences that start with the same chord, one of three chords, and a command whose own key (`cmd-t`) is the start of one.
fn sequences() -> config::KeysConfig {
    keys_with(None, &[("split-right", &["ctrl-a>r"]), ("split-down", &["ctrl-a>d"]), ("zoom-pane", &["cmd-k>cmd-s>z"]), ("next-tab", &["cmd-t>n"])])
}

/// What a timer does in a real run: the wait that is over is settled.
fn settle(cx: &mut TestAppContext) {
    cx.update(listen::settle);
}

#[gpui_kit::test]
fn a_sequence_runs_its_command_and_the_program_hears_neither_chord(cx: &mut TestAppContext) {
    let _guard = crate::probe::lock_window();
    let _clock = widgets::step_clock_in_test();
    let one = open(cx, &sequences(), "Terminal");
    one.press(cx, "ctrl-a");
    let hint = listen::hint(one.handle).expect("the hint is up while the next chord is waited for");
    assert_eq!(hint.typed.iter().map(|chord| chord.glyphs()).collect::<Vec<_>>(), ["\u{2303}A"]);
    let mut choices: Vec<String> = hint.choices.iter().map(|choice| format!("{} {}", choice.keys, choice.words)).collect();
    choices.sort();
    assert_eq!(choices, ["D Split down", "R Split right"]);
    assert!(one.ran().is_empty() && one.program().is_empty(), "the first chord alone runs nothing and is not typed");
    one.press(cx, "r");
    assert_eq!(one.ran(), ["split right"]);
    assert!(one.program().is_empty(), "neither chord reached the program: {:?}", one.program());
    assert!(listen::hint(one.handle).is_none(), "the hint is gone once a command ran");
}

#[gpui_kit::test]
fn a_sequence_of_three_chords_runs_at_the_third(cx: &mut TestAppContext) {
    let _guard = crate::probe::lock_window();
    let _clock = widgets::step_clock_in_test();
    let one = open(cx, &sequences(), "Terminal");
    one.press(cx, "cmd-k");
    assert!(one.ran().is_empty() && one.program().is_empty());
    one.press(cx, "cmd-s");
    let hint = listen::hint(one.handle).expect("still waiting after the second chord");
    assert_eq!(hint.typed.len(), 2);
    assert_eq!(hint.choices.iter().map(|choice| format!("{} {}", choice.keys, choice.words)).collect::<Vec<_>>(), ["Z Zoom pane"]);
    one.press(cx, "z");
    assert_eq!(one.ran(), ["zoom pane"]);
    assert!(one.program().is_empty(), "{:?}", one.program());
}

#[gpui_kit::test]
fn a_chord_that_is_a_command_of_its_own_still_runs_when_nothing_follows_it(cx: &mut TestAppContext) {
    let _guard = crate::probe::lock_window();
    let _clock = widgets::step_clock_in_test();
    let one = open(cx, &sequences(), "Terminal");
    one.press(cx, "cmd-t");
    assert!(one.ran().is_empty(), "the chord waits for what may follow it");
    widgets::advance_clock(Duration::from_millis(1499));
    settle(cx);
    assert!(one.ran().is_empty(), "and waits for the whole time");
    widgets::advance_clock(Duration::from_millis(1));
    settle(cx);
    assert_eq!(one.ran(), ["new tab"], "the first chord alone did what it always did, after the time");
    assert!(one.program().is_empty(), "{:?}", one.program());
    assert!(listen::hint(one.handle).is_none());
    // The same chord and then the second one is the sequence, and the first chord alone does not run.
    one.press(cx, "cmd-t n");
    assert_eq!(one.ran(), ["new tab", "next tab"]);
}

#[gpui_kit::test]
fn a_key_that_is_none_of_the_sequence_goes_back_to_the_window_in_the_order_it_was_pressed(cx: &mut TestAppContext) {
    let _guard = crate::probe::lock_window();
    let _clock = widgets::step_clock_in_test();
    let one = open(cx, &sequences(), "Terminal");
    one.press(cx, "cmd-t x");
    assert_eq!(one.ran(), ["new tab"], "the chord that was waited on ran first");
    assert_eq!(one.program(), ["x"], "and the key that broke the wait was typed after it, not lost");
    // A chord that starts only a sequence goes back to the program as it was pressed.
    one.press(cx, "ctrl-a q");
    assert_eq!(one.program(), ["x", "ctrl-a", "q"]);
    assert_eq!(one.ran(), ["new tab"]);
}

#[gpui_kit::test]
fn a_key_that_comes_after_the_time_gives_the_chord_back_and_is_heard_afresh(cx: &mut TestAppContext) {
    let _guard = crate::probe::lock_window();
    let _clock = widgets::step_clock_in_test();
    let one = open(cx, &sequences(), "Terminal");
    one.press(cx, "ctrl-a");
    widgets::advance_clock(Duration::from_millis(1500));
    assert!(listen::hint(one.handle).is_none(), "over at 1.5 s: the hint goes without a key");
    one.press(cx, "r");
    assert_eq!(one.program(), ["ctrl-a", "r"], "the chord and the key are the program's, in order");
    assert!(one.ran().is_empty());
}

#[gpui_kit::test]
fn escape_cancels_and_the_chords_of_the_wait_are_not_typed(cx: &mut TestAppContext) {
    let _guard = crate::probe::lock_window();
    let _clock = widgets::step_clock_in_test();
    let one = open(cx, &sequences(), "Terminal");
    one.press(cx, "ctrl-a escape");
    assert!(one.program().is_empty() && one.ran().is_empty(), "{:?} {:?}", one.program(), one.ran());
    assert!(listen::hint(one.handle).is_none());
    one.press(cx, "escape");
    assert_eq!(one.program(), ["escape"], "Esc with no wait on is the program's");
}

#[gpui_kit::test]
fn a_sequence_is_heard_wherever_the_keys_are_and_not_in_a_terminal_pane_only(cx: &mut TestAppContext) {
    let _guard = crate::probe::lock_window();
    let _clock = widgets::step_clock_in_test();
    let one = open(cx, &sequences(), "Elsewhere");
    one.press(cx, "ctrl-a r");
    assert_eq!(one.ran(), ["split right"]);
    assert!(one.program().is_empty(), "{:?}", one.program());
}

/// A sequence that begins with a letter, and one that begins with Control, for the keyboard in a field.
fn lettered() -> config::KeysConfig {
    keys_with(None, &[("split-right", &["g>h"]), ("split-down", &["ctrl-a>d"])])
}

/// The letters that a person types into the field that has the keyboard are the field's: held back for no wait and taken for no command. A wait that began with Control goes on
/// as it does anywhere.
fn typed_into(cx: &mut TestAppContext, context: &'static str) {
    let _guard = crate::probe::lock_window();
    let _clock = widgets::step_clock_in_test();
    let one = open(cx, &lettered(), context);
    one.press(cx, "g");
    assert_eq!(one.program(), ["g"], "{context}: the letter is typed at once, not held back");
    assert!(listen::hint(one.handle).is_none(), "{context}: no wait is on");
    one.press(cx, "h");
    assert_eq!(one.program(), ["g", "h"], "{context}: and the letter after it");
    assert!(one.ran().is_empty(), "{context}: the sequence did not run: {:?}", one.ran());
    one.press(cx, "ctrl-a d");
    assert_eq!(one.ran(), ["split down"], "{context}: a sequence that begins with Control is still heard");
    assert_eq!(one.program(), ["g", "h"], "{context}: and its chords are not typed");
}

#[gpui_kit::test]
fn the_letters_typed_into_the_palettes_search_run_no_sequence(cx: &mut TestAppContext) {
    typed_into(cx, "Palette");
}

#[gpui_kit::test]
fn the_letters_typed_into_a_field_run_no_sequence(cx: &mut TestAppContext) {
    typed_into(cx, "Field");
}

#[gpui_kit::test]
fn the_letters_typed_into_a_threads_field_run_no_sequence(cx: &mut TestAppContext) {
    typed_into(cx, "Composer");
}

#[gpui_kit::test]
fn a_sequence_that_begins_with_a_letter_is_still_heard_in_a_terminal_pane(cx: &mut TestAppContext) {
    let _guard = crate::probe::lock_window();
    let _clock = widgets::step_clock_in_test();
    let one = open(cx, &lettered(), "Terminal");
    one.press(cx, "g");
    assert!(listen::hint(one.handle).is_some(), "the letter waits for the next key in a pane");
    assert!(one.program().is_empty(), "{:?}", one.program());
    one.press(cx, "h");
    assert_eq!(one.ran(), ["split right"]);
    assert!(one.program().is_empty(), "{:?}", one.program());
}

/// A wait that ran out before the next key, and a letter typed into a field after it: the chord goes back to the window first, and the letter is typed at once and begins no wait of its own. The same
/// letter in a pane would begin one and be held back (`a_sequence_that_begins_with_a_letter_is_still_heard_in_a_terminal_pane`).
#[gpui_kit::test]
fn a_letter_typed_into_a_field_after_a_wait_ran_out_gives_the_chord_back_and_begins_no_wait(cx: &mut TestAppContext) {
    let _guard = crate::probe::lock_window();
    let _clock = widgets::step_clock_in_test();
    let one = open(cx, &lettered(), "Field");
    one.press(cx, "ctrl-a");
    assert!(listen::hint(one.handle).is_some(), "the chord that begins a sequence waits for the next key, in a field too");
    widgets::advance_clock(Duration::from_millis(1500));
    one.press(cx, "g");
    assert_eq!(one.program(), ["ctrl-a", "g"], "the chord that was held goes back first, and the letter is typed at once");
    assert!(listen::hint(one.handle).is_none(), "the letter began no wait: it was typed into a field");
    one.press(cx, "h");
    assert_eq!(one.program(), ["ctrl-a", "g", "h"], "and so is the letter after it");
    assert!(one.ran().is_empty(), "the sequence did not run: {:?}", one.ran());
}

#[gpui_kit::test]
fn with_no_sequence_set_every_key_is_the_programs(cx: &mut TestAppContext) {
    let _guard = crate::probe::lock_window();
    let _clock = widgets::step_clock_in_test();
    let one = open(cx, &keys_with(None, &[]), "Terminal");
    one.press(cx, "ctrl-a r escape");
    assert_eq!(one.program(), ["ctrl-a", "r", "escape"]);
    assert!(one.ran().is_empty() && listen::hint(one.handle).is_none());
}

#[gpui_kit::test]
fn the_prefix_and_a_sequence_stand_together(cx: &mut TestAppContext) {
    let _guard = crate::probe::lock_window();
    let _clock = widgets::step_clock_in_test();
    let keys = keys_with(Some("ctrl-b"), &[("split-right", &["ctrl-a>r"])]);
    let one = open(cx, &keys, "Terminal");
    one.press(cx, "ctrl-b c");
    one.press(cx, "ctrl-a r");
    assert_eq!(one.ran(), ["new tab", "split right"]);
    assert!(one.program().is_empty(), "{:?}", one.program());
    // The prefix's rules are tmux's: a key after it that is no choice is taken and nothing is given back.
    one.press(cx, "ctrl-b q");
    assert!(one.program().is_empty(), "{:?}", one.program());
}

#[gpui_kit::test]
fn the_keys_bound_again_do_not_make_a_sequence_run_twice(cx: &mut TestAppContext) {
    let _guard = crate::probe::lock_window();
    let _clock = widgets::step_clock_in_test();
    let one = open(cx, &sequences(), "Terminal");
    cx.update(|cx| {
        bind_keys_with(cx, &sequences());
        bind_keys_with(cx, &sequences());
    });
    one.press(cx, "ctrl-a d");
    assert_eq!(one.ran(), ["split down"], "one interceptor, however often the keys were bound");
}
