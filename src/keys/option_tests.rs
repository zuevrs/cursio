//! The Option key by side (`OptionKey`): which press counts as Alt is decided by `option_is_alt_with`, and what Alt then makes is what `encode_event`
//! always made, on the main screen, on the alternate screen and for a program that asked for the kitty protocol alike.

use super::*;

const LEFT: Option<OptionsHeld> = Some(OptionsHeld { left: true, right: false });
const RIGHT: Option<OptionsHeld> = Some(OptionsHeld { left: false, right: true });
const BOTH: Option<OptionsHeld> = Some(OptionsHeld { left: true, right: true });
const NEITHER: Option<OptionsHeld> = Some(OptionsHeld { left: false, right: false });
const EVERY_HAND: [Option<OptionsHeld>; 5] = [None, NEITHER, LEFT, RIGHT, BOTH];
const EVERY_CHOICE: [OptionKey; 5] = [OptionKey::Alt, OptionKey::Special, OptionKey::Left, OptionKey::Right, OptionKey::Auto];

/// A press of `source` that typed `text` under Option (what the layout makes of it; none where the platform gave no text).
fn press(source: &str, text: Option<&str>) -> Keystroke {
    let mut keystroke = crate::testkit::keys::parse(source).unwrap();
    keystroke.key_char = text.map(str::to_string);
    keystroke
}

/// What a pane sends for `keystroke` when the setting is `key`, the Option keys that are down are `held` and the screen is in `mode`.
fn sent(key: OptionKey, held: Option<OptionsHeld>, keystroke: &Keystroke, mode: TermMode) -> Option<Vec<u8>> {
    encode_event(keystroke, mode, option_is_alt_with(key, held, keystroke), Event::Press)
}

fn kitty_on() -> TermMode {
    TermMode::KITTY_KEYBOARD_PROTOCOL | TermMode::DISAMBIGUATE_ESC_CODES
}

#[test]
fn alt_and_special_ignore_the_side_and_left_and_right_follow_it() {
    let any = press("alt-b", Some("\u{222b}"));
    for held in EVERY_HAND {
        assert!(option_is_alt_with(OptionKey::Alt, held, &any), "{held:?}");
        assert!(!option_is_alt_with(OptionKey::Special, held, &any), "{held:?}");
    }
    // The key that is named is Alt and the other types characters.
    assert!(option_is_alt_with(OptionKey::Left, LEFT, &any));
    assert!(!option_is_alt_with(OptionKey::Left, RIGHT, &any));
    assert!(option_is_alt_with(OptionKey::Right, RIGHT, &any));
    assert!(!option_is_alt_with(OptionKey::Right, LEFT, &any));
}

#[test]
fn both_option_keys_down_the_one_that_is_alt_decides() {
    let any = press("alt-b", Some("\u{222b}"));
    assert!(option_is_alt_with(OptionKey::Left, BOTH, &any), "the left key is down, and it is the Alt one");
    assert!(option_is_alt_with(OptionKey::Right, BOTH, &any), "the right key is down, and it is the Alt one");
    assert_eq!(sent(OptionKey::Left, BOTH, &any, TermMode::NONE).unwrap(), b"\x1bb");
    assert_eq!(sent(OptionKey::Right, BOTH, &any, TermMode::NONE).unwrap(), b"\x1bb");
    // Neither of the two settings that ignore the side hears of it.
    assert!(sent(OptionKey::Special, BOTH, &any, TermMode::NONE).is_none());
    assert_eq!(sent(OptionKey::Alt, BOTH, &any, TermMode::NONE).unwrap(), b"\x1bb");
}

#[test]
fn an_event_that_says_no_side_is_alt_as_every_option_was() {
    let any = press("alt-b", Some("\u{222b}"));
    for key in [OptionKey::Left, OptionKey::Right] {
        assert!(option_is_alt_with(key, None, &any), "{key:?}: no event to ask (a script's key, a test)");
        assert!(option_is_alt_with(key, NEITHER, &any), "{key:?}: an event made by software has no device bit");
    }
}

#[test]
fn the_bytes_of_an_alt_key_are_the_old_ones_in_every_mode_and_a_special_one_is_the_old_text() {
    let modes = [
        TermMode::NONE,
        TermMode::APP_CURSOR,
        TermMode::ALT_SCREEN,
        TermMode::ALT_SCREEN | TermMode::APP_CURSOR,
        kitty_on(),
        kitty_on() | TermMode::ALT_SCREEN,
        kitty_on() | TermMode::REPORT_EVENT_TYPES | TermMode::REPORT_ALL_KEYS_AS_ESC,
    ];
    let presses = [
        press("alt-b", Some("\u{222b}")),
        press("alt-left", None),
        press("alt-backspace", None),
        press("alt-shift-f", Some("\u{cf}")),
        press("alt-space", Some("\u{a0}")),
        press("alt-.", Some("\u{2265}")),
        press("alt-1", Some("\u{a1}")),
    ];
    for mode in modes {
        for keystroke in &presses {
            let said = keystroke.unparse(crate::testkit::keys::MAC);
            let alt = encode_event(keystroke, mode, true, Event::Press);
            let special = encode_event(keystroke, mode, false, Event::Press);
            assert_eq!(sent(OptionKey::Alt, None, keystroke, mode), alt, "alt {mode:?} {said}");
            assert_eq!(sent(OptionKey::Special, LEFT, keystroke, mode), special, "special {mode:?} {said}");
            assert_eq!(sent(OptionKey::Left, LEFT, keystroke, mode), alt, "left, the left key {mode:?} {said}");
            assert_eq!(sent(OptionKey::Left, RIGHT, keystroke, mode), special, "left, the right key {mode:?} {said}");
            assert_eq!(sent(OptionKey::Right, RIGHT, keystroke, mode), alt, "right, the right key {mode:?} {said}");
            assert_eq!(sent(OptionKey::Right, LEFT, keystroke, mode), special, "right, the left key {mode:?} {said}");
        }
    }
}

#[test]
fn a_release_is_told_as_the_press_was() {
    // A program that asked to hear of releases hears the same Alt on the way up as on the way down, for the side that was down.
    let mode = kitty_on() | TermMode::REPORT_EVENT_TYPES;
    let keystroke = press("alt-b", Some("\u{222b}"));
    for (key, held, alt) in [(OptionKey::Left, LEFT, true), (OptionKey::Left, RIGHT, false), (OptionKey::Right, RIGHT, true), (OptionKey::Right, LEFT, false)] {
        assert_eq!(
            encode_event(&keystroke, mode, option_is_alt_with(key, held, &keystroke), Event::Release),
            encode_event(&keystroke, mode, alt, Event::Release),
            "{key:?} {held:?}"
        );
    }
    let down = encode_event(&keystroke, mode, true, Event::Press).unwrap();
    let up = encode_event(&keystroke, mode, true, Event::Release).unwrap();
    assert_ne!(down, up, "a release has its own bytes");
}

#[test]
fn an_option_with_a_dead_key_is_left_to_the_input_method_on_every_side_and_every_choice() {
    // Option-E, -U, -I, -N and -` on the US layout wait for the letter that goes under the accent; no setting takes that from a person.
    for (source, accent) in [("alt-e", "\u{b4}"), ("alt-u", "\u{a8}"), ("alt-i", "\u{2c6}"), ("alt-n", "\u{2dc}"), ("alt-`", "`")] {
        let keystroke = press(source, Some(accent));
        for key in EVERY_CHOICE {
            for held in EVERY_HAND {
                assert!(sent(key, held, &keystroke, TermMode::NONE).is_none(), "{source} {key:?} {held:?}");
                assert!(sent(key, held, &keystroke, TermMode::ALT_SCREEN).is_none(), "{source} {key:?} {held:?} on the alternate screen");
            }
        }
    }
}

#[test]
fn a_layout_that_types_nothing_under_option_has_nothing_to_lose_to_alt() {
    // The platform gave no text, or the same letter as without Option: `auto` is Alt, and a person who chose special characters gets the text.
    for typed in [None, Some("b"), Some("B")] {
        let keystroke = press("alt-b", typed);
        assert!(option_is_alt_with(OptionKey::Auto, None, &keystroke), "{typed:?}");
        assert_eq!(sent(OptionKey::Auto, None, &keystroke, TermMode::NONE).unwrap(), b"\x1bb", "{typed:?}");
        assert!(sent(OptionKey::Special, None, &keystroke, TermMode::NONE).is_none(), "{typed:?}: the text goes through the input method");
    }
}

#[test]
fn auto_is_alt_except_where_the_layout_puts_a_plain_sign_under_option() {
    // The US layout: every Option key makes a character of its own that no one types in a shell, so Alt keeps the whole keyboard.
    for (source, typed) in [("alt-b", "\u{222b}"), ("alt-f", "\u{192}"), ("alt-d", "\u{2202}"), ("alt-.", "\u{2265}"), ("alt-1", "\u{a1}"), ("alt-space", "\u{a0}")] {
        let keystroke = press(source, Some(typed));
        assert!(option_is_alt_with(OptionKey::Auto, None, &keystroke), "{source} {typed:?}");
    }
    // A German keyboard types `@`, `|`, `[`, `]`, `{`, `}`, `~` and `\` under Option, and no one can do without them.
    for (source, sign) in [("alt-l", "@"), ("alt-7", "|"), ("alt-5", "["), ("alt-6", "]"), ("alt-8", "{"), ("alt-9", "}"), ("alt-n", "~"), ("alt-shift-7", "\\")] {
        let keystroke = press(source, Some(sign));
        assert!(!option_is_alt_with(OptionKey::Auto, None, &keystroke), "{source} {sign:?}: the sign is what is wanted");
        assert!(sent(OptionKey::Auto, None, &keystroke, TermMode::NONE).is_none(), "{source} {sign:?}: it goes to the input method as text");
    }
    // The keys of the same keyboard that make no sign stay Alt: alt-b and alt-f still move by a word.
    assert!(option_is_alt_with(OptionKey::Auto, None, &press("alt-b", Some("\u{222b}"))));
    assert!(option_is_alt_with(OptionKey::Auto, None, &press("alt-f", Some("\u{192}"))));
}

#[test]
fn a_pane_of_a_person_who_never_chose_the_option_key_goes_by_auto_so_a_us_keyboard_stays_alt_and_a_german_one_types_its_signs() {
    // b1423: what a pane goes by when the file says nothing of the key. `auto` is not `special`: no Alt shortcut of a shell or an agent is lost on a layout that
    // has no plain sign under Option (the US one), where every Option key stays Alt, and a layout that has (German: `@`, `|`, `[`, `{` ...) types them.
    let by_default = crate::config::TerminalConfig::default().option();
    assert_eq!(by_default, OptionKey::Auto, "a file that says nothing");
    for (source, typed, sent_bytes) in [("alt-b", "\u{222b}", b"\x1bb"), ("alt-f", "\u{192}", b"\x1bf"), ("alt-d", "\u{2202}", b"\x1bd")] {
        assert_eq!(sent(by_default, None, &press(source, Some(typed)), TermMode::NONE).unwrap(), sent_bytes, "{source}: the US layout keeps Alt");
    }
    for (source, sign) in [("alt-l", "@"), ("alt-7", "|"), ("alt-5", "["), ("alt-8", "{")] {
        assert!(sent(by_default, None, &press(source, Some(sign)), TermMode::NONE).is_none(), "{source}: the German layout types {sign:?}");
    }
}

#[test]
fn the_layout_changing_between_two_presses_is_read_at_each_press() {
    // The left Option key stays down while the layout is switched (US, then German): each press is answered by what it typed.
    let us = press("alt-l", Some("\u{ac}"));
    let german = press("alt-l", Some("@"));
    assert_eq!(sent(OptionKey::Auto, LEFT, &us, TermMode::NONE).unwrap(), b"\x1bl");
    assert!(sent(OptionKey::Auto, LEFT, &german, TermMode::NONE).is_none());
    // The side does not depend on the layout: the left key stays the Alt one through the change.
    assert_eq!(sent(OptionKey::Left, LEFT, &us, TermMode::NONE).unwrap(), b"\x1bl");
    assert_eq!(sent(OptionKey::Left, LEFT, &german, TermMode::NONE).unwrap(), b"\x1bl");
    assert!(sent(OptionKey::Left, RIGHT, &german, TermMode::NONE).is_none());
}

#[test]
fn a_press_with_no_option_in_it_is_asked_of_no_one() {
    // The decision is made for presses that have Option in them; with none, nothing about it can change what a key sends.
    for source in ["b", "ctrl-c", "left", "shift-a"] {
        let keystroke = press(source, None);
        for key in EVERY_CHOICE {
            assert_eq!(
                encode_event(&keystroke, TermMode::NONE, option_is_alt(key, &keystroke), Event::Press),
                encode_event(&keystroke, TermMode::NONE, true, Event::Press),
                "{source} {key:?}"
            );
        }
    }
}

#[test]
fn a_test_has_no_native_event_to_ask() {
    // `key` steps of a script and tests carry no system event: the side is not known, and a Left or Right setting is Alt.
    assert_eq!(options_held_now(), None);
    let keystroke = press("alt-b", Some("\u{222b}"));
    assert!(option_is_alt(OptionKey::Left, &keystroke));
    assert!(option_is_alt(OptionKey::Right, &keystroke));
}
