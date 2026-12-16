//! What a Mac says of a press that types the letters and the signs of a layout that is not Latin, and what a program that asked for every key as an escape code is told of it. GPUI's platform for
//! the Mac names a key by the layout of Command (`parse_keystroke` in `gpui-pre-macos`, `events.rs`) and says what the layout types in `key_char`: on the Russian layout the key of `ф` is called `a`,
//! the key of the full stop `/`, and Shift on the key of `7`, which types `?`, is called `&` (a shifted sign is part of the name, and Shift is not held). Told by its name, a Russian letter reached
//! such a program as an English one. The presses below are written as the platform says them; Linux names a key by what it types, so the tests are a Mac's.

use super::*;
use crate::testkit::keys::parse;

/// What a program has on when it asked for the kitty protocol with every key as an escape code, and nothing else.
fn every_key() -> TermMode {
    TermMode::DISAMBIGUATE_ESC_CODES | TermMode::REPORT_ALL_KEYS_AS_ESC
}

fn told(words: &str, mode: TermMode, option_as_meta: bool, event: Event) -> Option<String> {
    encode_event(&parse(words).unwrap(), mode, option_as_meta, event).map(|bytes| String::from_utf8(bytes).unwrap())
}

/// The ways that a program can have asked for every key: alone, with the types of event, with the alternate keys, with the text, and with all of the protocol.
fn asked_for_every_key() -> [TermMode; 5] {
    [
        every_key(),
        every_key() | TermMode::REPORT_EVENT_TYPES,
        every_key() | TermMode::REPORT_ALTERNATE_KEYS,
        every_key() | TermMode::REPORT_ASSOCIATED_TEXT,
        TermMode::KITTY_KEYBOARD_PROTOCOL,
    ]
}

#[test]
fn what_the_russian_layout_types_is_text_for_a_program_that_asked_for_every_key() {
    // The letter on the key called `a`, with and without Shift; the full stop and the letters that stand on the keys of signs; and the comma, `?` and `№`, which Shift makes on the keys of
    // `/`, `7` and `3`, where the platform has put the Shift into the name of the key (`?`, `&`, `#`).
    for press in ["a->ф", "shift-a->Ф", "/->.", "?->,", ";->ж", "`->ё", "[->х", "&->?", "#->№"] {
        for mode in asked_for_every_key() {
            for event in [Event::Press, Event::Repeat, Event::Release] {
                assert_eq!(told(press, mode, true, event), None, "{press} {mode:?} {event:?}: it reaches the input method as the text it is");
            }
        }
    }
}

#[test]
fn a_press_of_a_latin_layout_is_told_as_it_always_was() {
    // The name of the key is what it types, the case of a letter apart.
    assert_eq!(told("a->a", every_key(), true, Event::Press).as_deref(), Some("\x1b[97u"));
    assert_eq!(told("shift-a->A", every_key(), true, Event::Press).as_deref(), Some("\x1b[97;2u"));
    assert_eq!(told("1->1", every_key(), true, Event::Press).as_deref(), Some("\x1b[49u"));
    assert_eq!(told("&->&", every_key(), true, Event::Press).as_deref(), Some("\x1b[38u"));
    // And a keystroke that a script made, with no text of its own.
    assert_eq!(told("a", every_key(), true, Event::Press).as_deref(), Some("\x1b[97u"));
    assert_eq!(told("a", every_key() | TermMode::REPORT_EVENT_TYPES, true, Event::Release).as_deref(), Some("\x1b[97;1:3u"));
}

#[test]
fn a_chord_on_the_russian_layout_is_told_by_its_key_as_ever() {
    // A chord has no text: the key that its Latin name says is what the program is told, so Control and the key of `с` is still Control-C.
    for mode in asked_for_every_key() {
        assert_eq!(told("ctrl-c", mode, true, Event::Press).as_deref(), Some("\x1b[99;5u"), "{mode:?}");
        assert_eq!(told("cmd-a", mode, true, Event::Press).as_deref(), Some("\x1b[97;9u"), "{mode:?}");
        // Option as Meta: the key and Alt, whatever the layout makes of the key under Option.
        assert_eq!(told("alt-a->å", mode, true, Event::Press).as_deref(), Some("\x1b[97;3u"), "{mode:?}");
    }
}

#[test]
fn a_program_that_did_not_ask_for_every_key_is_told_no_more_of_these_presses_than_before() {
    for press in ["a->ф", "shift-a->Ф", "/->.", "&->?"] {
        for mode in [TermMode::NONE, TermMode::DISAMBIGUATE_ESC_CODES, TermMode::DISAMBIGUATE_ESC_CODES | TermMode::REPORT_EVENT_TYPES | TermMode::REPORT_ALTERNATE_KEYS] {
            assert_eq!(told(press, mode, true, Event::Press), None, "{press} {mode:?}");
        }
    }
}
