//! The press that the keys which are down say (`pc::press_from`), which is what the recorder of a shortcut on a PC goes by when it can: the place of the key, and not the character that the
//! layout in use made of it. GPUI tells the character, and the same place types other characters on other layouts (the key of the `/` types `.` on a Russian keyboard, and the key of the
//! `2` types a `"` with Shift on a British one), while the number that `RegisterHotKey` is given goes by the key. The numbers are those of Windows for the keys, and are the same on every
//! system, so the rules are tried on every system.

use super::pc::{press_from, virtual_key};
use super::*;

const SHIFT_KEY: u32 = 0x10;
const CTRL_KEY: u32 = 0x11;
const ALT_KEY: u32 = 0x12;
const LEFT_CTRL: u32 = 0xA2;
const RIGHT_CTRL: u32 = 0xA3;
const LEFT_ALT: u32 = 0xA4;
const WIN_KEY: u32 = 0x5B;
/// The key at the place of the `/` of a US keyboard, the one at the place of the `.`, and the one at the place of the `2`.
const SLASH_KEY: u32 = 0xBF;
const DOT_KEY: u32 = 0xBE;
const TWO_KEY: u32 = 0x32;

/// What the recorder writes when the keys `down` are down and GPUI says the character `told`, with Control and Alt held.
fn written(down: &[u32], told: &str) -> Result<String, String> {
    spec_from(press_from(down), told, true, true, false, false)
}

#[test]
fn the_key_that_types_a_dot_on_the_russian_layout_is_recorded_as_the_key_of_the_slash_that_it_is() {
    // By the character it was the key of the dot, which is another key than the one that was pressed.
    assert_eq!(spec_for(".", true, true, false, false), Ok("ctrl-alt-.".to_string()));
    assert_eq!(written(&[CTRL_KEY, ALT_KEY, SLASH_KEY], "."), Ok("ctrl-alt-/".to_string()), "the key of the slash, whatever it types");
    // The letter that sits where the dot does is the dot's key, as it was, and so is a letter of the Russian layout that sits where a Latin one does.
    assert_eq!(written(&[CTRL_KEY, ALT_KEY, DOT_KEY], "\u{44e}"), Ok("ctrl-alt-.".to_string()));
    assert_eq!(written(&[CTRL_KEY, ALT_KEY, 0x41], "\u{444}"), Ok("ctrl-alt-a".to_string()));
}

#[test]
fn the_key_of_the_two_with_shift_is_the_key_of_the_two_on_a_layout_that_types_a_quote_with_it() {
    assert_eq!(spec_for("'", true, false, true, false), Ok("ctrl-shift-'".to_string()), "the character names the key of the quote");
    assert_eq!(spec_from(press_from(&[CTRL_KEY, SHIFT_KEY, TWO_KEY]), "'", true, false, true, false), Ok("ctrl-shift-2".to_string()));
}

#[test]
fn the_keys_held_with_the_key_are_the_left_and_the_right_ones_and_the_buttons_and_toggles_are_not_keys() {
    let press = |down: &[u32]| press_from(down).map(|press| (press.ctrl, press.alt, press.shift, press.cmd));
    let a = 0x41;
    assert_eq!(press(&[RIGHT_CTRL, LEFT_ALT, a]), Some((true, true, false, false)));
    assert_eq!(press(&[LEFT_CTRL, a]), Some((true, false, false, false)));
    assert_eq!(press(&[WIN_KEY, a]), Some((false, false, false, true)));
    assert_eq!(press(&[SHIFT_KEY, a]), Some((false, false, true, false)));
    assert_eq!(press(&[a]), Some((false, false, false, false)));
    // A button of the pointer that is down (a click on the recorder), and a key that stays on, are no second key.
    assert_eq!(press(&[0x01, CTRL_KEY, a]), Some((true, false, false, false)));
    assert_eq!(press(&[0x14, 0x90, CTRL_KEY, a]), Some((true, false, false, false)));
}

#[test]
fn what_the_keys_that_are_down_do_not_say_is_left_to_the_character() {
    // No key down (the press is over already), only the keys that are held, two keys at once, and a key that the table does not have (the keypad).
    assert_eq!(press_from(&[]), None);
    assert_eq!(press_from(&[CTRL_KEY, ALT_KEY]), None);
    assert_eq!(press_from(&[CTRL_KEY, 0x41, 0x42]), None);
    assert_eq!(press_from(&[CTRL_KEY, 0x61]), None);
    // The character is what is gone by then, as it always was.
    assert_eq!(spec_from(press_from(&[CTRL_KEY, ALT_KEY]), "i", true, true, false, false), Ok("ctrl-alt-i".to_string()));
    assert_eq!(spec_from(press_from(&[CTRL_KEY, 0x61]), "i", true, true, false, false), Ok("ctrl-alt-i".to_string()));
}

#[test]
fn every_key_of_the_table_is_told_by_its_place_and_by_no_other() {
    for (name, code, _) in KEYS {
        let key = virtual_key(*code).unwrap_or_else(|| panic!("{name} has no key of Windows"));
        let press = press_from(&[CTRL_KEY, key]).unwrap_or_else(|| panic!("{name} is not told by its place"));
        assert_eq!((press.code, press.ctrl), (*code, true), "{name}");
    }
}
