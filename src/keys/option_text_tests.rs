//! A character that Option types (`@` under Option-2 on a Swedish layout, `|` under Option-7 and `@` under Option-L on a German one) is text for every program, also for one that asked
//! to be told every key as an escape code and did not ask for the text with it: told as its key alone it would say `2` for a typed `@`, and the press would never reach the input method.

use super::*;

/// A press of `source` that typed `text` under Option (what the layout makes of it).
fn press(source: &str, text: &str) -> Keystroke {
    let mut keystroke = crate::testkit::keys::parse(source).unwrap();
    keystroke.key_char = Some(text.to_string());
    keystroke
}

/// What a program has on when it asked for the kitty protocol with every key as an escape code, and nothing of the text (`KITTY_KEYBOARD_PROTOCOL` is all five flags together, the text too).
fn every_key() -> TermMode {
    TermMode::DISAMBIGUATE_ESC_CODES | TermMode::REPORT_ALL_KEYS_AS_ESC
}

fn told(keystroke: &Keystroke, mode: TermMode, option_as_meta: bool, event: Event) -> Option<String> {
    encode_event(keystroke, mode, option_as_meta, event).map(|bytes| String::from_utf8(bytes).unwrap())
}

#[test]
fn an_option_that_types_a_sign_is_text_for_a_program_that_asked_for_every_key_as_an_escape_code() {
    // Option-2 on a Swedish layout; Option-7, Option-L, Option-5 and Option-Shift-7 on a German one.
    for (source, sign) in [("alt-2", "@"), ("alt-7", "|"), ("alt-l", "@"), ("alt-5", "["), ("alt-shift-7", "\\")] {
        let keystroke = press(source, sign);
        assert_eq!(told(&keystroke, every_key(), false, Event::Press), None, "{source} {sign:?}: it goes to the input method as text");
        for event in [Event::Press, Event::Repeat, Event::Release] {
            let mode = every_key() | TermMode::REPORT_EVENT_TYPES;
            assert_eq!(told(&keystroke, mode, false, event), None, "{source} {sign:?} {event:?}: no escape code for a press that is text, nor for its repeat or its release");
        }
    }
}

#[test]
fn the_same_press_is_alt_where_option_is_meta_and_has_its_text_where_the_program_asked_for_it() {
    let at = press("alt-2", "@");
    // Option as Meta: the key and Alt, as ever.
    assert_eq!(told(&at, every_key(), true, Event::Press).as_deref(), Some("\x1b[50;3u"));
    // A program that asked for the text with the key is told both, and no Alt.
    assert_eq!(told(&at, every_key() | TermMode::REPORT_ASSOCIATED_TEXT, false, Event::Press).as_deref(), Some("\x1b[50;;64u"));
}

#[test]
fn a_key_with_no_option_in_it_is_still_told_as_a_key_when_every_key_is_asked_for() {
    assert_eq!(told(&press("a", "a"), every_key(), false, Event::Press).as_deref(), Some("\x1b[97u"));
}
