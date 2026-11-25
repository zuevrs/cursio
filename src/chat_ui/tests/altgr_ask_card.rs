//! The AltGr key of a PC keyboard types a character, and Windows says it as Control and Alt held together with the character in `key_char` (`@` and `{` on a German or a French keyboard, `ł` on a
//! Polish one). Such a press is text and no chord: the card of a question that waits gives it to the person's message (`ask_dock::ask_key_target`) and not to the commands that Control and Alt
//! name, and a Mac, where that is not how a character is typed, reads the press as it always did.

use crate::chat_ui::ask_dock::{Keyed, ask_key_target};
use crate::chat_ui::field_keys::altgr_types;
use crate::keymap::windows::as_a_pc;
use gpui_kit::Keystroke;

/// The press of the key `key` under AltGr that types `typed`, as Windows tells it.
fn altgr(key: &str, typed: &str) -> Keystroke {
    let mut keys = crate::testkit::keys::parse(&format!("ctrl-alt-{key}")).expect("a key");
    keys.key_char = Some(typed.to_string());
    keys
}

/// A press that says Control and Alt and types nothing: a chord, on every system.
fn chord(key: &str) -> Keystroke {
    crate::testkit::keys::parse(&format!("ctrl-alt-{key}")).expect("a key")
}

const TYPED: [(&str, &str); 6] = [("q", "@"), ("7", "{"), ("8", "["), ("9", "]"), ("l", "\u{142}"), ("e", "\u{20ac}")];

#[test]
fn altgr_is_control_and_alt_that_type_something_and_only_on_a_pc() {
    for (key, typed) in TYPED {
        assert!(altgr_types(true, &altgr(key, typed)), "AltGr and {key} types {typed}");
        assert!(!altgr_types(false, &altgr(key, typed)), "a Mac says Control with Option for a chord");
    }
    assert!(!altgr_types(true, &chord("q")), "Control and Alt that type nothing are a chord");
    let mut blank = altgr("q", " ");
    assert!(!altgr_types(true, &blank), "a space is no character that a key types under AltGr");
    blank.key_char = Some("\u{1b}".into());
    assert!(!altgr_types(true, &blank), "and a control character is none either");
    let mut control = altgr("q", "q");
    control.modifiers.alt = false;
    assert!(!altgr_types(true, &control), "Control alone is a command, whatever the key makes of it");
    let mut windows_key = altgr("q", "@");
    windows_key.modifiers.platform = true;
    assert!(!altgr_types(true, &windows_key), "with the Windows key too it is a chord");
}

#[test]
fn a_character_typed_with_altgr_while_the_keyboard_is_on_the_card_begins_a_message_on_a_pc() {
    for (key, typed) in TYPED {
        let press = altgr(key, typed);
        as_a_pc(|| assert_eq!(ask_key_target(&press, 9, false, false), Keyed::Message(typed.to_string()), "AltGr and {key} types {typed}, and is no row's"));
        assert_eq!(ask_key_target(&press, 9, false, false), Keyed::Past, "a Mac reads Control with Option as a chord, as it always did");
    }
    // What is Control and Alt and types nothing, and Control alone with a digit, stay commands on a PC.
    as_a_pc(|| {
        assert_eq!(ask_key_target(&chord("q"), 9, false, false), Keyed::Past);
        let mut digit = crate::testkit::keys::parse("ctrl-3").expect("a key");
        digit.key_char = Some("3".into());
        assert_eq!(ask_key_target(&digit, 9, false, false), Keyed::Past);
    });
}
