//! Alt with a key that is a dead key, in the window of the workspace (`keymap/alt_text.rs`, rule 8 of `keymap/windows.rs`). On a Greek keyboard the key of `w` with Shift is a dead key (the tonos with the diaeresis), so
//! Alt, Shift and that key are the chord of Close tab that the system calls text: the window's focus is a pane, which takes text, and GPUI looks in no keymap for such a press. The root of the workspace runs the chord
//! itself, where it listens to the keys, after what an interceptor has taken, and a press that is no chord of Alt with a dead key is left as it was. Real presses through GPUI's input path, with the keys of a PC.

use super::door_tests::{quiet_workspace, tab_of};
use super::popover_kit::window;
use super::*;
use crate::keymap::windows::as_a_pc;
use crate::testkit::steps::settle;
use gpui_kit::{AnyWindowHandle, InputPreference, KeyDownEvent, Keystroke, Modifiers, PlatformInput, Subscription, TestAppContext};
use std::cell::RefCell;
use std::rc::Rc;

type Scene = (crate::probe::WindowGuard, AnyWindowHandle, Entity<Workspace>);

/// A window of three tabs, the first in front and the keyboard in its pane, with the keys that a PC's window binds.
fn open(cx: &mut TestAppContext) -> Scene {
    let (guard, handle, view) = window(cx, |window, cx| {
        as_a_pc(|| crate::app::bind_keys(cx));
        let mut ws = quiet_workspace(window, cx);
        for id in 1..=3_u32 {
            tab_of(&mut ws, &[id], &format!("alt text {id}"), window, cx);
        }
        ws.active = 0;
        ws
    });
    cx.update_window(handle, |_, window, cx| view.update(cx, |ws, cx| ws.focus_current(window, cx))).expect("the window is open");
    settle(cx, handle);
    (guard, handle, view)
}

fn tabs(cx: &mut TestAppContext, view: &Entity<Workspace>) -> usize {
    cx.read(|cx| view.read(cx).tabs.len())
}

/// A press as Windows gives it: the modifiers, the key as GPUI names it, what the layout types with it, and the word of the system that the text is what is meant.
fn made(held: Modifiers, key: &str, typed: Option<&str>, text: bool) -> KeyDownEvent {
    KeyDownEvent { keystroke: Keystroke { modifiers: held, key: key.to_string(), key_char: typed.map(str::to_string) }, is_held: false, prefer_character_input: text }
}

fn alt_shift() -> Modifiers {
    Modifiers { alt: true, shift: true, ..Modifiers::none() }
}

/// The press of Alt, Shift and the key of `w` of a Greek keyboard: a dead key, so the system calls it text.
fn greek() -> KeyDownEvent {
    made(alt_shift(), "w", Some("\u{385}"), true)
}

/// The press goes to the window as the system sends it, and the window settles. Whether the window stopped it: the system then types nothing of it, and no accent is left waiting for a letter.
fn press(cx: &mut TestAppContext, handle: AnyWindowHandle, event: KeyDownEvent) -> bool {
    let stopped = as_a_pc(|| cx.update_window(handle, |_, window, cx| !window.dispatch_event(PlatformInput::KeyDown(event), cx).propagate)).expect("the window is open");
    settle(cx, handle);
    stopped
}

/// What GPUI preferred for each press that came, as the interceptors are told it: the text where the focus takes text and the system says it is text, and the keys otherwise.
fn watch(cx: &mut TestAppContext) -> (Rc<RefCell<Vec<InputPreference>>>, Subscription) {
    let seen: Rc<RefCell<Vec<InputPreference>>> = Rc::default();
    let log = seen.clone();
    let hearing = cx.update(|cx| cx.intercept_keystrokes(move |event, _, _| log.borrow_mut().push(event.input_preference)));
    (seen, hearing)
}

#[gpui_kit::test]
fn alt_shift_and_the_key_of_w_closes_the_tab_on_a_greek_keyboard_although_the_system_calls_the_press_text(cx: &mut TestAppContext) {
    let (_guard, handle, view) = open(cx);
    let (preferred, _hearing) = watch(cx);
    assert_eq!(tabs(cx, &view), 3);
    assert!(press(cx, handle, greek()), "the window stops the press: it is the chord of Close tab, and no accent is left waiting for the next letter");
    assert_eq!(*preferred.borrow(), [InputPreference::CharacterInput], "GPUI gave the press to the text of the pane, and looked in no keymap for it");
    assert_eq!(tabs(cx, &view), 2, "Close tab ran, once");
}

#[gpui_kit::test]
fn the_same_chord_on_a_keyboard_where_the_key_is_no_dead_key_runs_as_it_always_did_and_once(cx: &mut TestAppContext) {
    let (_guard, handle, view) = open(cx);
    let (preferred, _hearing) = watch(cx);
    // A US keyboard: Alt and Shift with `w` types a capital `W` as text that nobody waits for, and the system does not call it text.
    assert!(press(cx, handle, made(alt_shift(), "w", Some("W"), false)), "the keymap's own binding takes the press");
    assert_eq!(*preferred.borrow(), [InputPreference::KeyBindings]);
    assert_eq!(tabs(cx, &view), 2, "Close tab ran once: the window does not run a chord that GPUI ran");
}

#[gpui_kit::test]
fn the_presses_that_are_no_chord_of_alt_with_a_dead_key_run_no_command_in_the_window(cx: &mut TestAppContext) {
    let (_guard, handle, view) = open(cx);
    // What the pane does with such a press is the pane's (`view.rs`, which reads AltGr and a dead key by the system it is built for): the window itself runs no command for any of them.
    // AltGr (Control and Alt), whose text is the person's: a German `@`, a Polish `ł`, and the key of the Greek `w`, which the table has no chord of with Control and Alt.
    let both = Modifiers { control: true, alt: true, ..Modifiers::none() };
    for (key, typed) in [("q", "@"), ("l", "\u{142}"), ("w", "\u{385}")] {
        press(cx, handle, made(both, key, Some(typed), true));
        assert_eq!(tabs(cx, &view), 3, "AltGr and {key} types {typed:?}: no command ran");
    }
    // A dead key alone, with Shift (the accent is for the letter that follows), and with Alt where the key has no chord.
    for (held, key, typed) in [(Modifiers::none(), "^", "^"), (Modifiers { shift: true, ..Modifiers::none() }, "w", "\u{385}"), (Modifiers { alt: true, ..Modifiers::none() }, "^", "^")] {
        press(cx, handle, made(held, key, Some(typed), true));
        assert_eq!(tabs(cx, &view), 3, "a dead key {key} with {held:?}: no command ran");
    }
}

#[gpui_kit::test]
fn what_an_interceptor_took_is_not_run_again_by_the_window(cx: &mut TestAppContext) {
    let (_guard, handle, view) = open(cx);
    // The press that an interceptor takes is nobody else's: the window runs no chord for it, as it runs none for a press that a binding of the keymap ran.
    let _taker = cx.update(|cx| cx.intercept_keystrokes(|_, _, cx| cx.stop_propagation()));
    assert!(press(cx, handle, greek()), "the press was taken");
    assert_eq!(tabs(cx, &view), 3, "and Close tab did not run");
}
