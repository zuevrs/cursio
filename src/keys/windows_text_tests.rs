//! A press on a PC that types another character than its key says, for a program that asked to be told of every key (the eighth flag of the kitty protocol). Windows names a key by its virtual key,
//! which is the Latin letter whatever the layout types: the key of `ф` says `a`, the key that an accent was put on says its letter, and the space that ends an accent says a space and types the accent.
//! Told as a code, the Russian letter would be an `a` to the program, and an accent would never meet its letter, for the system makes the letter of the two only for presses that went to the text. So
//! such a press is text, as every text key is when the program did not ask for all of them, and a press whose key says what it types is told as it was.

use super::*;
use crate::keymap::windows::as_a_pc;
use gpui_kit::Modifiers;

fn flags(bits: u8) -> TermMode {
    TermMode::from(alacritty_terminal::vte::ansi::KeyboardModes::from_bits_truncate(bits))
}

/// A press as Windows gives it: `key` is the key by its virtual key, and `typed` is what the layout types with it.
fn press(key: &str, typed: &str, shift: bool) -> Keystroke {
    Keystroke { modifiers: Modifiers { shift, ..Modifiers::none() }, key: key.to_string(), key_char: Some(typed.to_string()) }
}

/// What a PC's pane tells a program that has these flags on, of this key and what happened to it.
fn told(keystroke: &Keystroke, bits: u8, event: Event) -> Option<String> {
    as_a_pc(|| encode_event(keystroke, flags(bits), true, event)).map(|bytes| String::from_utf8(bytes).unwrap())
}

#[test]
fn the_letters_that_a_layout_types_are_text_for_a_program_that_asked_for_every_key() {
    // Russian, Turkish (the dotless `ı` on the key of `i`), Greek and Hebrew: the key says a Latin letter and the layout types another.
    let typed = [("a", "\u{444}", false), ("a", "\u{424}", true), ("q", "\u{439}", false), ("m", "\u{44c}", false), ("i", "\u{131}", false), ("a", "\u{3b1}", false), ("a", "\u{5e9}", false)];
    for bits in [8, 9, 11, 25, 31] {
        for (key, text, shift) in typed {
            let keystroke = press(key, text, shift);
            for event in [Event::Press, Event::Repeat, Event::Release] {
                assert_eq!(told(&keystroke, bits, event), None, "flags {bits}: {text} on the key of {key} is text ({event:?})");
            }
        }
    }
}

#[test]
fn the_letter_that_an_accent_makes_with_the_key_after_it_is_text_too() {
    // The accent went to the text, so the system holds it for the press that comes next, and that press has to go there to be made a letter of: the key says `a`, and the press types `â`.
    for bits in [8, 11, 25] {
        for (key, text) in [("a", "\u{e2}"), ("e", "\u{e9}"), ("o", "\u{f6}"), ("space", "^"), ("space", "\u{b4}"), ("b", "^b")] {
            assert_eq!(told(&press(key, text, false), bits, Event::Press), None, "flags {bits}: {text:?} on {key}");
        }
    }
}

#[test]
fn a_press_whose_key_says_what_it_types_is_told_as_it_was() {
    // The same keys on a keyboard of English, with Caps Lock and with Shift, the digits and the signs that Windows names by what they type, and the letters of other layouts that have the letter on its own key.
    for (key, text, shift, as_told) in [
        ("a", "a", false, "\x1b[97u"),
        ("a", "A", true, "\x1b[97;2u"),
        ("a", "A", false, "\x1b[97u"),
        ("space", " ", false, "\x1b[32u"),
        ("5", "5", false, "\x1b[53u"),
        ("!", "!", false, "\x1b[33u"),
        ("\u{11f}", "\u{11f}", false, "\x1b[287u"),
        ("\u{11e}", "\u{11f}", false, "\x1b[287u"),
        ("\u{e9}", "\u{e9}", false, "\x1b[233u"),
    ] {
        assert_eq!(told(&press(key, text, shift), 9, Event::Press).as_deref(), Some(as_told), "{text:?} on {key}");
    }
    assert_eq!(told(&press("a", "a", false), 11, Event::Release).as_deref(), Some("\x1b[97;1:3u"));
}

#[test]
fn a_chord_on_another_layout_is_still_the_key_that_it_stands_on() {
    // Control makes no text, and the key of `ф` with it is the `a` that the program is to hear.
    let chord = Keystroke { modifiers: Modifiers { control: true, ..Modifiers::none() }, key: "a".to_string(), key_char: None };
    assert_eq!(told(&chord, 9, Event::Press).as_deref(), Some("\x1b[97;5u"));
    assert_eq!(told(&chord, 11, Event::Release).as_deref(), Some("\x1b[97;5:3u"));
}

#[test]
fn a_mac_names_the_key_by_what_it_types_and_is_told_as_it_was() {
    // Not a PC (a test is a Mac's window): the key of `ф` says `ф`, and the Shift of a digit is the sign that it makes (`!`, with no Shift held: a Mac takes Shift into the key, as it does for every
    // key that is not a lower case letter). The digit with Shift held is a PC's press, and a Mac that was given it would tell it as text (`types_beside_its_key`).
    let told_on_a_mac = |keystroke: &Keystroke| encode_event(keystroke, flags(9), true, Event::Press).map(|bytes| String::from_utf8(bytes).unwrap());
    assert_eq!(told_on_a_mac(&press("\u{444}", "\u{444}", false)).as_deref(), Some("\x1b[1092u"));
    assert_eq!(told_on_a_mac(&press("!", "!", false)).as_deref(), Some("\x1b[33u"));
}
