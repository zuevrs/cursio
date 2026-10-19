//! What a shortcut is written as in a key box (P2-10 of the audit of 2026-10-19): Control is the Mac's own sign, U+2303 (⌃), and never a
//! caret. One function writes every key box of the window (`Hotkey::describe`, by `describe_key`: Settings and the welcome card both ask
//! it) and the palette's keys are made of the same text (`controls::key_caps`).
//!
//! The sign is in San Francisco itself: CoreText gives the system font (`.SystemUIFont`, which the key box is set in) its own glyph for
//! U+2303, not the caret's, so no font of a fallback draws it.

use crate::controls;
use crate::settings_ui::describe_key;

#[test]
fn control_is_the_mac_sign_in_every_key_box_whatever_it_is_held_with_and_never_a_caret() {
    let mut written = 0;
    for bits in 0..16u8 {
        let (ctrl, alt, shift, cmd) = (bits & 1 != 0, bits & 2 != 0, bits & 4 != 0, bits & 8 != 0);
        // A key that cannot be a shortcut (nothing held with it that leaves typing alone) is refused where it is recorded.
        let Ok(spec) = crate::hotkey::spec_for("k", ctrl, alt, shift, cmd) else { continue };
        written += 1;
        let said = describe_key(true, &spec);
        assert_eq!(said.contains('\u{2303}'), ctrl, "{spec} is written {said:?}: Control is the sign U+2303, exactly when it is held");
        assert!(!said.contains('^'), "{spec} is written {said:?}: Control is a sign and never a caret");
        // The signs come in the order of the Mac's own menus, Control, Option, Shift, Command, and the key after them.
        let signs: Vec<char> = said.chars().filter(|ch| "\u{2303}\u{2325}\u{21e7}\u{2318}".contains(*ch)).collect();
        let mut held = Vec::new();
        for (on, sign) in [(ctrl, '\u{2303}'), (alt, '\u{2325}'), (shift, '\u{21e7}'), (cmd, '\u{2318}')] {
            if on {
                held.push(sign);
            }
        }
        assert_eq!(signs, held, "{spec} is written {said:?}");
        // A cap for each sign and one for the key: the palette and the welcome card draw it so.
        let caps = controls::key_caps(&said);
        assert_eq!(caps.len(), held.len() + 1, "{said:?} is {caps:?}");
        assert_eq!(&caps[..held.len()], &held.iter().map(char::to_string).collect::<Vec<_>>()[..], "{said:?} is {caps:?}");
    }
    assert!(written >= 8, "the keys that can be shortcuts were walked: {written}");
}

#[test]
fn a_key_box_that_is_off_or_refused_says_so_in_words_and_not_in_signs() {
    assert_eq!(describe_key(false, "ctrl-alt-w"), "off");
    assert!(describe_key(true, "not a key").contains("not valid"));
}
