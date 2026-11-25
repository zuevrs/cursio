//! A key that types a letter while the keyboard is on the words (the page that begins a Thread, and the words of a Thread that wait for a message) begins a message with it
//! (`letter_on_words::letter_of`). The AltGr key of a PC keyboard types a character and says Control and Alt to do it: `@`, `{` and `ł` are letters of the message, and no chord of the window's.
//! A Mac says no such thing, and reads Control with Option as it always did.

use crate::chat_ui::letter_on_words::letter_of;
use crate::keymap::windows::as_a_pc;
use gpui_kit::Keystroke;

/// The press of the key `key` under AltGr that types `typed`, as Windows tells it.
fn altgr(key: &str, typed: &str) -> Keystroke {
    let mut keys = crate::testkit::keys::parse(&format!("ctrl-alt-{key}")).expect("a key");
    keys.key_char = Some(typed.to_string());
    keys
}

#[test]
fn a_character_typed_with_altgr_while_the_keyboard_is_on_the_words_is_a_letter_on_a_pc() {
    // `\u{20ac}` is a mark that is no letter, and is left alone as it was; the others are the plain marks and the letters that a person begins a message with.
    for (key, typed) in [("q", "@"), ("7", "{"), ("8", "["), ("l", "\u{142}")] {
        let press = altgr(key, typed);
        as_a_pc(|| assert_eq!(letter_of(&press).as_deref(), Some(typed), "AltGr and {key} types {typed}"));
        assert_eq!(letter_of(&press), None, "a Mac does not take Control with Option for a letter");
    }
    as_a_pc(|| {
        assert_eq!(letter_of(&altgr("e", "\u{20ac}")), None, "a mark that is no letter is left alone");
        assert_eq!(letter_of(&crate::testkit::keys::parse("ctrl-alt-q").expect("a key")), None, "Control and Alt that type nothing are a chord");
        let mut control = crate::testkit::keys::parse("ctrl-q").expect("a key");
        control.key_char = Some("q".into());
        assert_eq!(letter_of(&control), None, "Control alone is a command");
    });
}
