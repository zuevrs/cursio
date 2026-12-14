//! A key that is held down is sent again and again by the system, and a repeat is nobody's second press (`key_repeat.rs`): a held Escape puts away what is on top and not the line under it, a
//! held Backspace that has emptied the line does not leave the page that it was typed on, and the key that turns the palette on turns it once. Real keys through GPUI's input path with the app's
//! own keys, in a window of three tabs; the events are the ones the system sends, a press that says it is held and a key that is let go of.

use super::palette_pages_tests::{into_the_picker, is_picker, open, standing};
use super::*;
use crate::testkit::steps::{press_keys as press, send};
use crate::workspace::notice::Action;
use gpui_kit::{AnyWindowHandle, KeyDownEvent, KeyUpEvent, PlatformInput, TestAppContext};

/// A key as the system sends it the first time it is pressed: the hand is on it still, and the release comes later.
fn down(cx: &mut TestAppContext, handle: AnyWindowHandle, key: &str) {
    let keystroke = crate::testkit::keys::parse(key).expect("a keystroke");
    send(cx, handle, vec![PlatformInput::KeyDown(KeyDownEvent { keystroke, is_held: false, prefer_character_input: false })]);
    cx.run_until_parked();
}

/// The same key as the system sends it while the hand stays on it: a press that says it is held.
fn repeat(cx: &mut TestAppContext, handle: AnyWindowHandle, key: &str) {
    let keystroke = crate::testkit::keys::parse(key).expect("a keystroke");
    send(cx, handle, vec![PlatformInput::KeyDown(KeyDownEvent { keystroke, is_held: true, prefer_character_input: false })]);
    cx.run_until_parked();
}

/// The key is let go of.
fn up(cx: &mut TestAppContext, handle: AnyWindowHandle, key: &str) {
    let keystroke = crate::testkit::keys::parse(key).expect("a keystroke");
    send(cx, handle, vec![PlatformInput::KeyUp(KeyUpEvent { keystroke })]);
    cx.run_until_parked();
}

/// The window has been sent a repeat of a key already: in any session a key was held before the one that matters, and a script or a test that never sends one is never taken for a hand that holds a key.
fn the_system_repeats_keys(cx: &mut TestAppContext, handle: AnyWindowHandle) {
    repeat(cx, handle, "f19");
    up(cx, handle, "f19");
}

/// The line that waits for an answer, put up as the window puts it up while a clone runs.
fn ask_to_stop_a_clone(cx: &mut TestAppContext, handle: AnyWindowHandle, view: &Entity<Workspace>) {
    cx.update_window(handle, |_, window, cx| {
        view.update(cx, |ws, cx| ws.notice_asking("Cloning example", Action::CancelClone(crate::gitops::clone::Cancel::default()), window, cx))
    })
    .expect("the window is open");
    cx.run_until_parked();
}

fn waits(cx: &mut TestAppContext, view: &Entity<Workspace>) -> bool {
    cx.update(|cx| view.read(cx).notices.waits())
}

#[gpui_kit::test]
fn a_held_escape_puts_away_what_is_on_top_and_not_the_line_under_it(cx: &mut TestAppContext) {
    let (_guard, handle, view) = open(cx);
    the_system_repeats_keys(cx, handle);
    ask_to_stop_a_clone(cx, handle, &view);
    press(cx, handle, "cmd-p");
    assert!(standing(cx, &view).4, "the key opens the search over the line");
    assert!(waits(cx, &view), "the line that waits went when the search opened");

    down(cx, handle, "escape");
    assert!(!standing(cx, &view).4, "the press did not put the search away");
    assert!(waits(cx, &view), "the press put away the line that is under the search");
    for _ in 0..3 {
        repeat(cx, handle, "escape");
    }
    assert!(waits(cx, &view), "a repeat of the key that is held put away the line under what the press had put away");

    // The hand lets go and presses again: that is a press of its own.
    up(cx, handle, "escape");
    down(cx, handle, "escape");
    assert!(!waits(cx, &view), "a second press of Escape does not put the line away");
}

#[gpui_kit::test]
fn escape_pressed_twice_by_a_hand_puts_two_things_away(cx: &mut TestAppContext) {
    let (_guard, handle, view) = open(cx);
    the_system_repeats_keys(cx, handle);
    ask_to_stop_a_clone(cx, handle, &view);
    press(cx, handle, "cmd-p");

    down(cx, handle, "escape");
    up(cx, handle, "escape");
    assert!(!standing(cx, &view).4 && waits(cx, &view), "the first press puts the search away and leaves the line");
    down(cx, handle, "escape");
    up(cx, handle, "escape");
    assert!(!waits(cx, &view), "the second press, quick as a hand can make it, puts the line away");
}

#[gpui_kit::test]
fn a_held_backspace_that_has_emptied_the_line_does_not_leave_the_page_it_was_typed_on(cx: &mut TestAppContext) {
    let (_guard, handle, view) = open(cx);
    the_system_repeats_keys(cx, handle);
    into_the_picker(cx, handle, &view, "pages");
    assert!(is_picker(cx, &view), "the picker of looks is in front, with the search behind it");
    press(cx, handle, "a b");

    // The hand stays on Backspace: the letters go, and the key that goes on after the last of them is the field's, which has nothing left to take.
    down(cx, handle, "backspace");
    repeat(cx, handle, "backspace");
    for _ in 0..3 {
        repeat(cx, handle, "backspace");
    }
    assert!(is_picker(cx, &view), "the repeats of a held Backspace took the page back after the line was empty");
    assert!(standing(cx, &view).4, "and the search is still open");

    // A press of its own, after the hand has let go, is the one that leaves.
    up(cx, handle, "backspace");
    down(cx, handle, "backspace");
    assert!(!is_picker(cx, &view), "a press on an empty line does not go back a page");
    assert!(standing(cx, &view).0, "the page it goes back to is the search");
}

#[gpui_kit::test]
fn a_held_key_of_the_palette_turns_it_on_once(cx: &mut TestAppContext) {
    // MENDED to what holds on a PC that draws slowly: the table of keys (`key_repeat`) takes a press of a chord for the system's repeat only when it comes within `CHORD_CHAIN` of the last one, on the clock
    // that motion reads, and that is the real one unless a test steps it. The draw of the palette that the first press opens took longer than that in a test binary on a Windows PC, so the repeat was read as
    // a press of a hand and turned the search off again (the key is the palette's: the keymap gives the press to `TogglePalette` there as on a Mac). The test is of what a repeat is given to and not of
    // how fast a window draws, so the clock is held and the gap between two presses is the one that the test makes.
    let _clock = crate::widgets::step_clock_in_test();
    let (_guard, handle, view) = open(cx);
    the_system_repeats_keys(cx, handle);

    down(cx, handle, "cmd-p");
    assert!(standing(cx, &view).4, "the key does not open the search");
    for _ in 0..3 {
        repeat(cx, handle, "cmd-p");
    }
    assert!(standing(cx, &view).4, "a repeat of the key that is held turned the search off, or on and off again");

    up(cx, handle, "cmd-p");
    down(cx, handle, "cmd-p");
    assert!(!standing(cx, &view).4, "a press of its own, after the hand let go, does not turn the search off");
}
