//! What a pane tells a program that asked for every key, of the presses of the layouts that Windows ships. A press is made the way GPUI's platform for Windows makes it (`parse_normal_key` in
//! `gpui-pre-windows`) from the rows of `keymap::win_layout_fixtures_tests`, which were read from the layouts of the system: a key is named by its virtual key (a letter key by its Latin letter on every
//! layout, a key of signs or digits by what it types), Shift is spent on the name of a key of signs or digits and stays held on a letter, and `key_char` is what the layout types. A press that the pane
//! tells as a code has to name the character that was typed; one that it does not tell is text, which reaches the program by the input method alone: not as a press, a repeat or a release. A chord
//! (Control or Alt held) is the key that it stands on, as it is on a keyboard of English.

use super::*;
use crate::keymap::win_layout_fixtures_tests::{DVORAK, FRENCH, GERMAN, GREEK, HEBREW, POLISH, RUSSIAN, Rows, UKRAINIAN, US};
use crate::keymap::windows::as_a_pc;
use gpui_kit::Modifiers;

/// The ways that a program has asked for every key: alone, with the types of event, with the alternate keys, with the text, and with all of the protocol.
const EVERY_KEY: [u8; 8] = [8, 9, 10, 11, 12, 24, 26, 31];

const EVENTS: [Event; 3] = [Event::Press, Event::Repeat, Event::Release];

fn flags(bits: u8) -> TermMode {
    TermMode::from(alacritty_terminal::vte::ansi::KeyboardModes::from_bits_truncate(bits))
}

/// What the pane of a PC tells a program with these flags on, of a press and of what becomes of it.
fn told(keystroke: &Keystroke, bits: u8, event: Event) -> Option<String> {
    as_a_pc(|| encode_event(keystroke, flags(bits), true, event)).map(|bytes| String::from_utf8(bytes).unwrap())
}

/// The layouts of the fixtures, by the name that a test says them by.
fn layouts() -> [(&'static str, &'static Rows); 9] {
    [("US", &US), ("Russian", &RUSSIAN), ("Ukrainian", &UKRAINIAN), ("German", &GERMAN), ("French", &FRENCH), ("Greek", &GREEK), ("Hebrew", &HEBREW), ("Polish", &POLISH), ("Dvorak", &DVORAK)]
}

/// Whether Windows names the key by a Latin letter and leaves Shift held with it: a key of letters. A key of signs or digits is named by the character that it types, and Shift is spent on that name
/// (`need_to_convert_to_shifted_key`).
fn is_a_letter_key(name: &str) -> bool {
    name.len() == 1 && name.as_bytes()[0].is_ascii_alphabetic()
}

/// The small letter of a capital, when it is a letter that has two cases.
fn small_letter(capital: &str) -> Option<String> {
    let mut chars = capital.chars();
    let (Some(only), None) = (chars.next(), chars.next()) else { return None };
    let small: String = only.to_lowercase().collect();
    (small != only.to_string()).then_some(small)
}

/// A press of one key of a layout, with Shift held or not, as GPUI's platform for Windows says it. `None` where the rows do not say what the key types: nothing with Shift (the `²` of a French
/// keyboard), and a letter key with nothing held whose letter has no small one (Hebrew types its letters plain, and the rows say only what Shift makes of the key).
fn press(row: &(&str, [&str; 2]), shift: bool) -> Option<Keystroke> {
    let (_, [name, shifted]) = row;
    if shifted.is_empty() {
        return None;
    }
    if shift {
        return Some(if is_a_letter_key(name) {
            Keystroke { modifiers: Modifiers { shift: true, ..Modifiers::none() }, key: name.to_string(), key_char: Some(shifted.to_string()) }
        } else {
            Keystroke { modifiers: Modifiers::none(), key: shifted.to_string(), key_char: Some(shifted.to_string()) }
        });
    }
    let typed = if is_a_letter_key(name) { small_letter(shifted)? } else { name.to_string() };
    Some(Keystroke { modifiers: Modifiers::none(), key: name.to_string(), key_char: Some(typed) })
}

/// The character that a told code names: the first number of `CSI number ; ... u`.
fn named(code: &str) -> char {
    let number: String = code.trim_start_matches("\x1b[").chars().take_while(char::is_ascii_digit).collect();
    char::from_u32(number.parse().expect("a code begins with a number")).expect("the number is a character")
}

/// The press of a key that types `typed` and is named `key`, with these held.
fn typing(key: &str, typed: &str, modifiers: Modifiers) -> Keystroke {
    Keystroke { modifiers, key: key.to_string(), key_char: Some(typed.to_string()) }
}

fn held(control: bool, alt: bool, shift: bool) -> Modifiers {
    Modifiers { control, alt, shift, ..Modifiers::none() }
}

#[test]
fn what_is_told_as_a_code_names_the_character_that_was_typed_and_the_rest_is_text_on_every_layout() {
    let (mut codes, mut text) = (0, 0);
    for (layout, rows) in layouts() {
        for row in rows {
            for shift in [false, true] {
                let Some(keystroke) = press(row, shift) else { continue };
                let typed = keystroke.key_char.clone().unwrap();
                for bits in EVERY_KEY {
                    let press_told = told(&keystroke, bits, Event::Press);
                    match &press_told {
                        Some(code) => {
                            codes += 1;
                            let small: String = typed.chars().flat_map(char::to_lowercase).collect();
                            assert_eq!(named(code).to_string(), small, "{layout} {keystroke:?} flags {bits}: a code that names another character than the one typed is a key that the program mistakes");
                        }
                        None => text += 1,
                    }
                    // What is text is never told in another way: a repeat and a release of it say nothing either.
                    for event in [Event::Repeat, Event::Release] {
                        if press_told.is_none() {
                            assert_eq!(told(&keystroke, bits, event), None, "{layout} {keystroke:?} flags {bits}: text is told as {event:?}");
                        }
                    }
                }
            }
        }
    }
    assert!(codes > 1000 && text > 500, "both ways were met on the rows: {codes} codes and {text} texts");
}

#[test]
fn the_russian_letters_on_the_keys_that_windows_names_by_a_latin_letter_are_text_in_every_state() {
    let mut keys = 0;
    for row in RUSSIAN.iter().filter(|row| is_a_letter_key(row.1[0])) {
        let [name, capital] = row.1;
        keys += 1;
        let small = small_letter(capital).expect("a Russian letter has a small one");
        // Nothing held, Shift, Caps Lock (the capital with no Shift) and Caps Lock with Shift (the small letter with Shift held).
        for (shift, typed) in [(false, small.as_str()), (true, capital), (false, capital), (true, small.as_str())] {
            let keystroke = typing(name, typed, held(false, false, shift));
            for bits in EVERY_KEY {
                for event in EVENTS {
                    assert_eq!(told(&keystroke, bits, event), None, "{typed} on the key of {name} (Shift {shift}), flags {bits}, {event:?}: the pane would say `{name}` of it, and the program would type that");
                }
            }
        }
    }
    assert_eq!(keys, 26, "every letter key of the Russian layout was tried");
}

#[test]
fn composed_output_is_text_whatever_made_it() {
    // What an accent and the key after it type, as `ToUnicode` makes it of the pending accent and the press: the letter with the accent, the accent and the letter when they do not meet, the accent
    // alone for the space that ends it, an accent after an accent, and the letter with its marks as one character or as two (a Vietnamese vowel), with Shift or not.
    let composed = [
        ("a", "\u{e2}"),
        ("e", "\u{e9}"),
        ("n", "\u{f1}"),
        ("c", "\u{e7}"),
        ("u", "\u{fc}"),
        ("o", "\u{f5}"),
        ("b", "^b"),
        ("t", "\u{b4}t"),
        ("x", "`x"),
        ("space", "^"),
        ("space", "\u{b4}"),
        ("space", "`"),
        ("space", "\u{a8}"),
        ("space", "~"),
        ("^", "^^"),
        ("\u{b4}", "\u{b4}\u{b4}"),
        ("e", "e\u{302}\u{323}"),
        ("e", "\u{1ec7}"),
        ("a", "a\u{300}"),
    ];
    for (key, typed) in composed {
        for shift in [false, true] {
            let keystroke = typing(key, typed, held(false, false, shift));
            for bits in EVERY_KEY {
                for event in EVENTS {
                    assert_eq!(told(&keystroke, bits, event), None, "{typed:?} on the key of {key} (Shift {shift}), flags {bits}, {event:?}");
                }
            }
        }
    }
    // The capital of what an accent makes, which the key still says as a small letter.
    assert_eq!(told(&typing("a", "\u{c2}", held(false, false, true)), 8, Event::Press), None);
}

#[test]
fn a_key_that_says_what_it_types_is_told_to_a_program_that_asked_for_every_key_and_to_no_other() {
    // The keys of English in the ordinary state: a code each, as the table says, and nothing for a program that did not ask for every key of them.
    for (key, typed, shift, as_told) in [("a", "a", false, "\x1b[97u"), ("a", "A", true, "\x1b[97;2u"), ("e", "E", false, "\x1b[101u"), ("7", "7", false, "\x1b[55u"), ("space", " ", false, "\x1b[32u")] {
        let keystroke = typing(key, typed, held(false, false, shift));
        assert_eq!(told(&keystroke, 8, Event::Press).as_deref(), Some(as_told), "{typed:?} on {key}");
        for bits in [0, 1, 2, 4, 16] {
            assert_eq!(told(&keystroke, bits, Event::Press), None, "{typed:?} on {key}: a program that did not ask for every key (flags {bits}) is told no code of it");
        }
    }
}

#[test]
fn a_key_held_and_let_go_is_told_once_each_time_with_no_text_of_its_own() {
    // Press, the repeats of a held key, and its release, for a program that asked for the codes, the types of event and every key: each a code of the one key, and none the text `a`.
    let english = typing("a", "a", Modifiers::none());
    let told_all: Vec<_> = EVENTS.iter().map(|event| told(&english, 11, *event).unwrap()).collect();
    assert_eq!(told_all, ["\x1b[97u", "\x1b[97;1:2u", "\x1b[97;1:3u"]);
    // The same key on a layout whose key it does not say: no code for any of the three, so the text that the system makes of the press is the only thing that the program gets of it.
    let russian = typing("a", "\u{444}", Modifiers::none());
    assert_eq!(EVENTS.map(|event| told(&russian, 11, event)), [None, None, None]);
}

/// A chord of Control, Alt or both, with the character that the layout types with it (`typed`, none under Control, which makes a control character that GPUI leaves out).
fn chord(key: &str, typed: Option<&str>, control: bool, alt: bool, shift: bool) -> Keystroke {
    Keystroke { modifiers: held(control, alt, shift), key: key.to_string(), key_char: typed.map(str::to_string) }
}

#[test]
fn a_chord_on_the_russian_layout_is_the_chord_of_the_english_key_that_it_stands_on() {
    let mut keys = 0;
    for (legend, [name, capital]) in RUSSIAN {
        // The keys of letters say their Latin letter (the legend), and the seven keys of signs that the layout gives letters say theirs (`ъ`, `х`, `э`, `ж`, `б`, `ю`, `ё`): the key of English that is in
        // the same place. The other keys of signs are named by what they type, and a chord on one is another key's than the English one of its place.
        let (english, typed) = if is_a_letter_key(name) {
            (name, small_letter(capital).expect("a Russian letter has a small one"))
        } else if !name.is_ascii() {
            (legend, name.to_string())
        } else {
            continue;
        };
        keys += 1;
        let letter = is_a_letter_key(name);
        for (control, alt, shift) in [(true, false, false), (false, true, false), (true, true, false), (true, false, true), (false, true, true)] {
            // Shift is spent on the name of a key of signs, so a chord with it is another key's there.
            if shift && !letter {
                continue;
            }
            // Alt with the key of the grave accent is text in the pane of any PC (`is_dead` takes the grave for the dead key of a Mac's Option): not a thing that a layout changes.
            if alt && !control && english == "`" {
                continue;
            }
            // Control makes a control character, which has no text; Alt types what the key types, with Shift as the layout makes it.
            let (typed_here, typed_there) = if control { (None, None) } else if shift { (Some(capital.to_string()), Some(english.to_uppercase())) } else { (Some(typed.clone()), Some(english.to_string())) };
            let here = chord(name, typed_here.as_deref(), control, alt, shift);
            let there = chord(english, typed_there.as_deref(), control, alt, shift);
            // The alternate keys tell what Shift makes of the key, which is another character on this layout; the rest is the same.
            let asked: [u8; 4] = if shift { [0, 1, 3, 8] } else { [0, 1, 3, 31] };
            for bits in asked {
                for event in EVENTS {
                    assert_eq!(told(&here, bits, event), told(&there, bits, event), "{name} (the {english} of English) with control {control}, alt {alt}, shift {shift}, flags {bits}, {event:?}");
                }
            }
        }
    }
    assert_eq!(keys, 26 + 7, "the letter keys and the seven keys of signs that carry letters");
}

#[test]
fn the_literal_shortcuts_of_english_are_told_as_they_were() {
    // (key; held: Control, Alt, Shift; typed; the bytes for a program that asked for nothing; the bytes for one that asked for the codes that are told apart, flag 1)
    let table = [
        ("a", (true, false, false), None, "\x01", "\x1b[97;5u"),
        ("c", (true, false, false), None, "\x03", "\x1b[99;5u"),
        ("d", (true, false, false), None, "\x04", "\x1b[100;5u"),
        ("z", (true, false, false), None, "\x1a", "\x1b[122;5u"),
        ("[", (true, false, false), None, "\x1b", "\x1b[91;5u"),
        ("\\", (true, false, false), None, "\x1c", "\x1b[92;5u"),
        ("]", (true, false, false), None, "\x1d", "\x1b[93;5u"),
        ("/", (true, false, false), None, "\x1f", "\x1b[47;5u"),
        ("space", (true, false, false), None, "\0", "\x1b[32;5u"),
        ("b", (false, true, false), Some("b"), "\x1bb", "\x1b[98;3u"),
        ("f", (false, true, false), Some("f"), "\x1bf", "\x1b[102;3u"),
        (".", (false, true, false), Some("."), "\x1b.", "\x1b[46;3u"),
        ("b", (false, true, true), Some("B"), "\x1bB", "\x1b[98;4u"),
        ("a", (true, true, false), None, "\x1b\x01", "\x1b[97;7u"),
        ("backspace", (false, true, false), None, "\x1b\x7f", "\x1b[127;3u"),
        ("tab", (false, false, true), None, "\x1b[Z", "\x1b[9;2u"),
        ("enter", (false, false, false), None, "\r", "\r"),
        ("tab", (false, false, false), None, "\t", "\t"),
        ("backspace", (false, false, false), None, "\x7f", "\x7f"),
    ];
    for (key, (control, alt, shift), typed, plain, with_codes) in table {
        let keystroke = chord(key, typed, control, alt, shift);
        for (bits, expected) in [(0, plain), (1, with_codes)] {
            // On a PC and on a system that is not one: what makes a press text on a PC (`types_other_than_its_key`) has none of these.
            assert_eq!(told(&keystroke, bits, Event::Press).as_deref(), Some(expected), "{keystroke:?} flags {bits} on a PC");
            let elsewhere = encode_event(&keystroke, flags(bits), true, Event::Press).map(|bytes| String::from_utf8(bytes).unwrap());
            assert_eq!(elsewhere.as_deref(), Some(expected), "{keystroke:?} flags {bits}");
        }
    }
    // A letter of English with nothing held, or with Shift, is text for a program that did not ask for every key: the input method types it.
    for (typed, shift) in [("a", false), ("A", true)] {
        for bits in [0, 1, 3] {
            assert_eq!(told(&typing("a", typed, held(false, false, shift)), bits, Event::Press), None, "{typed} flags {bits}");
        }
    }
}

#[test]
fn a_release_is_left_alone_only_for_a_key_whose_last_press_went_to_the_text() {
    // The encoder alone cannot tell it: once the layout is done with an accent, the release of the key that it was put on says the key's own letter (the press said `â`), and the release of an `a` is a
    // code for a program that asked for the types of event. The pane keeps what became of each press, and this is what it keeps.
    assert_eq!(told(&typing("a", "\u{e2}", Modifiers::none()), 11, Event::Press), None);
    assert_eq!(told(&typing("a", "a", Modifiers::none()), 11, Event::Release).as_deref(), Some("\x1b[97;1:3u"));
    let mut keys = TextKeys::default();
    assert!(!keys.released("a"), "a key that was never pressed is let go as ever");
    // A press that went to the text, and the repeats of it: one release, and the next is the key's own.
    keys.pressed("a", true);
    keys.pressed("a", true);
    assert!(keys.released("a"));
    assert!(!keys.released("a"), "a release ends what its press began");
    // A key that the program was told of is not one that went to the text, whatever it was before.
    keys.pressed("a", true);
    keys.pressed("a", false);
    assert!(!keys.released("a"));
    // Keys are told apart by what they are named: the press of one does not leave another's release alone.
    keys.pressed("a", true);
    keys.pressed("b", false);
    assert!(!keys.released("b"));
    assert!(keys.released("a"));
    keys.pressed("space", true);
    assert!(!keys.released("a") && keys.released("space"));
}

#[test]
fn alt_with_the_grave_key_is_alt_on_a_pc_and_the_dead_key_of_option_on_a_mac() {
    // The grave is the character of a key on a PC (the US layout has no dead grave, and Alt does not change what a key types there): Alt and it are the Escape and the key, as they are with any other
    // key. A layout that makes it an accent says so with the press (a dead key), which the pane leaves to the text before it asks what the press is. On a Mac the same press is the dead key of Option.
    let alt_grave = chord("`", Some("`"), false, true, false);
    for (bits, expected) in [(0, "\x1b`"), (1, "\x1b[96;3u"), (3, "\x1b[96;3u"), (31, "\x1b[96;3u")] {
        assert_eq!(told(&alt_grave, bits, Event::Press).as_deref(), Some(expected), "flags {bits} on a PC");
        assert_eq!(encode_event(&alt_grave, flags(bits), true, Event::Press), None, "flags {bits} on a system that is not a PC: left to the input method");
    }
    // The accents that only a dead key types are text under Alt on a PC too.
    for accent in ["\u{b4}", "\u{a8}"] {
        for bits in [0, 1] {
            assert_eq!(told(&chord(accent, Some(accent), false, true, false), bits, Event::Press), None, "{accent:?} flags {bits}");
        }
    }
}

#[test]
fn alt_with_a_key_that_makes_a_letter_of_another_alphabet_is_still_alt() {
    // Alt does not change what a key types on Windows (AltGr is Control and Alt together, and goes to the text), so the letter under Alt is what the layout types plain: on the key of `ф` it is `ф`,
    // which is no sign, and the press is Alt and `a` for the program.
    let russian = typing("a", "\u{444}", held(false, true, false));
    let english = typing("a", "a", held(false, true, false));
    for bits in [0, 1, 3, 31] {
        assert_eq!(told(&russian, bits, Event::Press), told(&english, bits, Event::Press), "flags {bits}");
    }
    assert_eq!(told(&russian, 0, Event::Press).as_deref(), Some("\x1ba"));
}

#[test]
fn alt_with_a_key_that_types_a_sign_is_alt_on_a_pc_under_the_setting_that_leaves_signs_to_the_layout() {
    // `Auto` is Alt except where a layout puts a plain sign under Option. A PC has no such place: Alt types nothing of its own (what a layout types under AltGr is Control and Alt together, which the pane
    // leaves to the text before it asks), so the key of `q` of a Greek keyboard, which types `;`, and the keys of `q` and `w` of a Hebrew one, which type a slash and a quote, are Alt with it as the others are.
    for (key, typed) in [("q", ";"), ("q", "/"), ("w", "'")] {
        let with_alt = chord(key, Some(typed), false, true, false);
        assert!(as_a_pc(|| option_is_alt_with(OptionKey::Auto, None, &with_alt)), "{typed} on the key of {key} under Alt on a PC");
        // Where Option types such a sign (a Mac), the setting leaves the key to the layout as it did.
        assert!(!option_is_alt_with(OptionKey::Auto, None, &with_alt), "{typed} on the key of {key} under Option where it types the sign");
    }
    // Every press of every layout of the fixtures with Alt held is Alt on a PC: no layout makes a sign of Alt alone.
    let mut presses = 0;
    for (layout, rows) in layouts() {
        for row in rows {
            for shift in [false, true] {
                let Some(mut keystroke) = press(row, shift) else { continue };
                keystroke.modifiers.alt = true;
                presses += 1;
                assert!(as_a_pc(|| option_is_alt_with(OptionKey::Auto, None, &keystroke)), "{layout} {keystroke:?}");
            }
        }
    }
    assert!(presses > 600, "{presses} presses were tried");
    // The other words of the setting say what they said.
    let with_alt = chord("q", Some(";"), false, true, false);
    for (word, expected) in [(OptionKey::Alt, true), (OptionKey::Special, false)] {
        assert_eq!(as_a_pc(|| option_is_alt_with(word, None, &with_alt)), expected, "{word:?} on a PC");
        assert_eq!(option_is_alt_with(word, None, &with_alt), expected, "{word:?} elsewhere");
    }
}
