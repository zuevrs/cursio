#![cfg(windows)]
//! AltGr as Windows sends it: Control and Alt held together, with the key and the character that the layout makes of it (`@` and `€` of a German
//! keyboard, `ł` of a Polish one), and the system's word that the character is what is wanted (`prefer_character_input`). The press is the
//! character. The pane leaves it to the text (`replace_text_in_range`, which the window does for a press that nobody took) and sends no bytes
//! for it: a shell takes the Escape and the control code of a Control-Alt chord for a key, and never for the sign.
use super::ground_window_tests::Pane;
use super::*;
use gpui_kit::{Keystroke, Modifiers, PlatformInput, TestAppContext};

fn both() -> Modifiers {
    Modifiers { control: true, alt: true, ..Modifiers::none() }
}

/// The press that the AltGr key makes with a key: `key` is the key as the layout names it, `typed` what it types with AltGr.
fn altgr(key: &str, typed: &str) -> KeyDownEvent {
    KeyDownEvent { keystroke: Keystroke { modifiers: both(), key: key.to_string(), key_char: Some(typed.to_string()) }, is_held: false, prefer_character_input: true }
}

impl Pane {
    /// A press goes to the pane as the window gets it from the system. Whether the pane took it: a press that nobody took goes on to the text.
    fn press_is_taken(&self, cx: &mut TestAppContext, event: KeyDownEvent) -> bool {
        cx.update_window(self.handle, |_, window, cx| {
            let focus = self.view.read(cx).focus.clone();
            window.focus(&focus, cx);
            !window.dispatch_event(PlatformInput::KeyDown(event), cx).propagate
        })
        .expect("the window is open")
    }

    /// What the pane was asked to send, one entry for each time.
    fn asked_to_send(&self, cx: &mut TestAppContext) -> Vec<Vec<u8>> {
        cx.update(|cx| self.terminal.read(cx).written_bytes())
    }
}

#[gpui_kit::test]
fn altgr_with_a_key_is_left_to_the_text_and_sends_no_bytes_of_a_chord(cx: &mut TestAppContext) {
    let pane = Pane::open(cx, 123, false);
    // The German `@` and `€` (on Q and E), the Polish `ł` (on L), and the digits that carry braces and brackets: the keys that a Control-Alt chord has a code for.
    for (key, typed) in [("q", "@"), ("e", "\u{20ac}"), ("l", "\u{142}"), ("7", "{"), ("8", "[")] {
        let taken = pane.press_is_taken(cx, altgr(key, typed));
        assert!(!taken, "AltGr and {key} types {typed:?}: the press goes on to the text");
        let sent = pane.asked_to_send(cx);
        assert!(sent.is_empty(), "AltGr and {key} types {typed:?}: no bytes are sent for the press, and these were: {sent:?}");
    }
}

#[gpui_kit::test]
fn control_and_alt_with_a_key_that_types_nothing_is_still_the_chord_a_program_hears(cx: &mut TestAppContext) {
    let pane = Pane::open(cx, 124, false);
    // A keyboard with no AltGr key: the press has no text, and is the Escape and the control code that a pane has always sent for it.
    let chord = KeyDownEvent { keystroke: Keystroke { modifiers: both(), key: "q".to_string(), key_char: None }, is_held: false, prefer_character_input: false };
    assert!(pane.press_is_taken(cx, chord), "the pane takes the chord");
    assert_eq!(pane.asked_to_send(cx), vec![b"\x1b\x11".to_vec()]);
}

#[gpui_kit::test]
fn the_character_of_altgr_is_what_the_pane_sends_when_the_window_hands_the_press_on_as_text(cx: &mut TestAppContext) {
    let pane = Pane::open(cx, 125, false);
    // What the window does with a press that nobody took (`Window::dispatch_keystroke`): the character goes to the input handler of the pane, as the system's own text does.
    cx.update_window(pane.handle, |_, window, cx| {
        let focus = pane.view.read(cx).focus.clone();
        window.focus(&focus, cx);
        window.dispatch_keystroke(Keystroke { modifiers: both(), key: "q".to_string(), key_char: Some("@".to_string()) }, cx);
    })
    .expect("the window is open");
    assert_eq!(pane.asked_to_send(cx), vec![b"@".to_vec()]);
}