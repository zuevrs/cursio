#![cfg(windows)]
//! AltGr as Windows sends it: Control and Alt held together, with the key and the character that the layout makes of it (`@` and `€` of a German
//! keyboard, `ł` of a Polish one), and the system's word that the character is what is wanted (`prefer_character_input`). The press is the
//! character. The pane leaves it to the text (`replace_text_in_range`, which the window does for a press that nobody took) and sends no bytes
//! for it: a shell takes the Escape and the control code of a Control-Alt chord for a key, and never for the sign. The same goes for the other presses that the system means for the text
//! (the letters of a layout that the key does not say, and the accents that wait for a letter), for a program that asked to be told of every key.
use super::ground_window_tests::Pane;
use super::*;
use crate::keymap::explain::{Reads, Where};
use crate::keymap::windows::as_a_pc;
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

    /// A key is let go, as the window gets it from the system. Whether the pane took it.
    fn release_is_taken(&self, cx: &mut TestAppContext, keystroke: Keystroke) -> bool {
        cx.update_window(self.handle, |_, window, cx| {
            let focus = self.view.read(cx).focus.clone();
            window.focus(&focus, cx);
            !window.dispatch_event(PlatformInput::KeyUp(KeyUpEvent { keystroke }), cx).propagate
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
fn the_release_of_an_altgr_key_is_left_alone_as_its_press_was(cx: &mut TestAppContext) {
    let pane = Pane::open(cx, 126, false);
    // A program that asked for the codes of keys that are told apart (1) and for the release of each (2) hears of keys, and the character of AltGr is no key of its: the press was text and
    // sent no code, so a release of Control, Alt and the letter would be told of a key that was never pressed.
    pane.print(cx, "\x1b[=3;1u");
    for (key, typed) in [("q", "@"), ("e", "\u{20ac}"), ("l", "\u{142}"), ("7", "{")] {
        assert!(!pane.press_is_taken(cx, altgr(key, typed)), "AltGr and {key}: the press goes on to the text");
        assert!(!pane.release_is_taken(cx, altgr(key, typed).keystroke), "AltGr and {key}: the release is not taken either");
    }
    let sent = pane.asked_to_send(cx);
    assert!(sent.is_empty(), "no bytes are sent for the press or the release of what AltGr types, and these were: {sent:?}");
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
fn a_chord_of_control_and_alt_that_types_nothing_is_told_with_its_release_to_a_program_that_asked(cx: &mut TestAppContext) {
    let pane = Pane::open(cx, 127, false);
    pane.print(cx, "\x1b[=3;1u");
    let chord = Keystroke { modifiers: both(), key: "q".to_string(), key_char: None };
    assert!(pane.press_is_taken(cx, KeyDownEvent { keystroke: chord.clone(), is_held: false, prefer_character_input: false }), "the pane takes the chord");
    assert!(pane.release_is_taken(cx, chord), "and its release");
    assert_eq!(pane.asked_to_send(cx), vec![b"\x1b[113;7u".to_vec(), b"\x1b[113;7:3u".to_vec()]);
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

/// A press as Windows gives it: `key` is the key by its virtual key (a Latin letter whatever the layout types), `typed` what the layout types with it.
fn typing(key: &str, typed: &str, shift: bool) -> Keystroke {
    Keystroke { modifiers: Modifiers { shift, ..Modifiers::none() }, key: key.to_string(), key_char: Some(typed.to_string()) }
}

fn pressed(keystroke: Keystroke, prefer_character_input: bool) -> KeyDownEvent {
    KeyDownEvent { keystroke, is_held: false, prefer_character_input }
}

#[gpui_kit::test]
fn the_letters_of_a_layout_that_its_key_does_not_say_are_left_to_the_text_and_so_are_their_releases(cx: &mut TestAppContext) {
    let pane = Pane::open(cx, 128, false);
    // A program that asked for codes that are told apart (1), for the release of each key (2) and for every key as a code (8).
    pane.print(cx, "\x1b[=11;1u");
    // The keys of `ф`, `Ф` and `й` of a Russian keyboard: Windows names each by its virtual key, which is `a` or `q`, and the layout types the letter.
    for (key, typed, shift) in [("a", "\u{444}", false), ("a", "\u{424}", true), ("q", "\u{439}", false)] {
        let keystroke = typing(key, typed, shift);
        assert!(!as_a_pc(|| pane.press_is_taken(cx, pressed(keystroke.clone(), false))), "{typed} on the key of {key}: the press goes on to the text");
        assert!(!as_a_pc(|| pane.release_is_taken(cx, keystroke)), "{typed} on the key of {key}: the release is no key's that the program was told of");
    }
    let sent = pane.asked_to_send(cx);
    assert!(sent.is_empty(), "no code is sent for the letters of the layout, and these were: {sent:?}");
    // The same program, with a key of English: told as a code, and its release.
    let english = typing("a", "a", false);
    assert!(as_a_pc(|| pane.press_is_taken(cx, pressed(english.clone(), false))), "the pane takes the press of a letter that its key says");
    assert!(as_a_pc(|| pane.release_is_taken(cx, english)), "and its release");
    assert_eq!(pane.asked_to_send(cx), vec![b"\x1b[97u".to_vec(), b"\x1b[97;1:3u".to_vec()]);
}

#[gpui_kit::test]
fn an_accent_that_waits_for_its_letter_goes_to_the_text_also_when_a_program_asked_for_every_key(cx: &mut TestAppContext) {
    let pane = Pane::open(cx, 129, false);
    // A program that asked for codes that are told apart (1) and for every key as a code (8).
    pane.print(cx, "\x1b[=9;1u");
    // The `^` of a German keyboard and the `´` of a Spanish one, as Windows says a dead key: the key and the accent that it types, and the word that the press is for the text.
    for (key, accent) in [("^", "^"), ("\u{b4}", "\u{b4}")] {
        assert!(!as_a_pc(|| pane.press_is_taken(cx, pressed(typing(key, accent, false), true))), "the dead key {key}: the press goes on to the text, which keeps the accent for the letter");
        // The letter that comes of it: the key says `a`, and the press types the letter with the accent.
        assert!(!as_a_pc(|| pane.press_is_taken(cx, pressed(typing("a", "\u{e2}", false), false))), "the letter that the accent makes goes to the text as well");
    }
    let sent = pane.asked_to_send(cx);
    assert!(sent.is_empty(), "no code is sent for an accent or for the letter that it makes, and these were: {sent:?}");
    // The same program, with a key that is no accent: told as a code.
    assert!(as_a_pc(|| pane.press_is_taken(cx, pressed(typing("e", "e", false), false))), "the pane takes the press of an `e`");
    assert_eq!(pane.asked_to_send(cx), vec![b"\x1b[101u".to_vec()]);
}

/// What the pane says it does with a press by itself, as `Explain a shortcut` asks it (`TerminalView::reads_by_itself`), before the press is made.
fn reads(pane: &Pane, cx: &mut TestAppContext, keystroke: &Keystroke) -> Option<Reads> {
    cx.update(|cx| pane.view.read(cx).reads_by_itself(keystroke, cx))
}

#[gpui_kit::test]
fn explain_a_shortcut_says_that_the_pane_types_what_altgr_makes_and_that_a_chord_with_no_text_or_a_russian_letter_is_the_programs(cx: &mut TestAppContext) {
    let pane = Pane::open(cx, 130, false);
    // AltGr with a key: the pane types the character, and the press goes on to the text, as the answer says.
    for (key, typed) in [("q", "@"), ("e", "\u{20ac}"), ("l", "\u{142}"), ("7", "{")] {
        assert_eq!(reads(&pane, cx, &altgr(key, typed).keystroke), Some(Reads::GivenTo(Where::OptionText)), "AltGr and {key} types {typed:?}: the pane types it");
        assert!(!pane.press_is_taken(cx, altgr(key, typed)), "AltGr and {key}: the press goes on to the text");
    }
    assert!(pane.asked_to_send(cx).is_empty(), "no bytes are sent for what AltGr types");
    // A keyboard with no AltGr key: the press has no text and is the chord that a program has always been sent.
    let chord = Keystroke { modifiers: both(), key: "q".to_string(), key_char: None };
    assert_eq!(reads(&pane, cx, &chord), None, "a chord of Control and Alt that types nothing is the program's");
    assert!(pane.press_is_taken(cx, KeyDownEvent { keystroke: chord, is_held: false, prefer_character_input: false }), "the pane takes the chord and sends it");
    assert_eq!(pane.asked_to_send(cx), vec![b"\x1b\x11".to_vec()]);
    // The letters of a Russian keyboard are text: the key says `a` or `q`, the layout types the letter, and the press goes on to the text with no code sent.
    for (key, typed, shift) in [("a", "\u{444}", false), ("a", "\u{424}", true), ("q", "\u{439}", false)] {
        let keystroke = typing(key, typed, shift);
        assert_eq!(reads(&pane, cx, &keystroke), None, "{typed} on the key of {key}: the program gets the letter as text");
        assert!(!as_a_pc(|| pane.press_is_taken(cx, pressed(keystroke, false))), "{typed} on the key of {key}: the press goes on to the text");
    }
    assert_eq!(pane.asked_to_send(cx), vec![b"\x1b\x11".to_vec()], "and nothing was sent for them");
}

/// The presses that the layouts of this Windows session make for the text, asked of the system as GPUI asks it (`keymap/windows_session_presses_tests.rs`), go to a pane as the window is given them: AltGr with a character, an accent
/// that waits for its letter, and a letter that its key does not say (the key of `ф` says `a`). The program of the pane asked for every key as a code (flags 1, 2 and 8), which is the one that would be sent a code for any key:
/// the pane leaves these to the text, and sends none.
#[gpui_kit::test]
fn what_the_layouts_of_the_session_type_for_the_text_is_left_to_it_by_a_pane_whose_program_asked_for_every_key(cx: &mut TestAppContext) {
    use crate::keymap::windows_session_presses_tests::{say_what_is_missing, session};
    let pane = Pane::open(cx, 142, false);
    pane.print(cx, "\x1b[=11;1u");
    let mut replayed = [0usize; 3];
    for layout in session() {
        for press in &layout.presses {
            let held = &press.keystroke.modifiers;
            let typed = press.keystroke.key_char.as_deref();
            let a_letter_of_another_alphabet = typed.is_some_and(|text| text.chars().count() == 1 && text.chars().all(|c| c.is_alphabetic() && !c.is_ascii()));
            let on_the_key_of_a_latin_letter = press.keystroke.key.len() == 1 && press.keystroke.key.chars().all(|c| c.is_ascii_lowercase());
            let kind = if held.control && held.alt && typed.is_some() {
                0
            } else if press.dead && !held.control && !held.alt {
                1
            } else if !press.dead && !held.control && !held.alt && on_the_key_of_a_latin_letter && a_letter_of_another_alphabet {
                2
            } else {
                continue;
            };
            let taken = as_a_pc(|| pane.press_is_taken(cx, press.event()));
            assert!(!taken, "{}: the key of {} with {} types {typed:?}: the press goes on to the text", layout.called(), press.legend, press.held.words);
            replayed[kind] += 1;
        }
    }
    let sent = pane.asked_to_send(cx);
    assert!(sent.is_empty(), "no code is sent for what the layouts type for the text, and these were: {sent:?}");
    if replayed == [0; 3] {
        eprintln!("BLOCKED: no layout of this session types with AltGr, makes an accent or has letters of another alphabet: the pane is not asked about them, and none of this is a physical keyboard's");
        return;
    }
    say_what_is_missing("the pane's reading of its presses");
    eprintln!("REPLAYED: {} AltGr presses, {} accents and {} letters of other alphabets went through a pane: all left to the text, no code sent", replayed[0], replayed[1], replayed[2]);
}