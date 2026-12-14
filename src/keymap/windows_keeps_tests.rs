//! The keys that Windows keeps for itself are refused when a person records one for a command, on a PC, and each is refused with a reason; no key of the PC's own table is among
//! them, and a Mac refuses none. The recorder is the one of the Keyboard page and of the palette's `Set shortcut` (`edit::hear`).

use super::chord::Chord;
use super::edit::{self, Heard};
use super::windows::{ENTRIES, Plan, as_a_pc};
use super::windows_keeps::why;

/// What Windows keeps, as a hand would press it.
const KEPT: [&str; 14] = [
    "cmd-space",
    "cmd-l",
    "cmd-d",
    "ctrl-cmd-left",
    "alt-tab",
    "alt-shift-tab",
    "ctrl-alt-tab",
    "ctrl-alt-delete",
    "ctrl-shift-escape",
    "alt-escape",
    "ctrl-escape",
    "alt-f4",
    "alt-space",
    "cmd-shift-s",
];

fn chord(text: &str) -> Chord {
    Chord::parse(text).unwrap_or_else(|| panic!("{text} is not a chord"))
}

#[test]
fn a_pc_refuses_every_key_that_windows_keeps_and_gives_a_reason_for_each() {
    for text in KEPT {
        let chord = chord(text);
        let reason = why(true, &chord.key, chord.mods);
        assert!(reason.is_some_and(|words| !words.trim().is_empty()), "{text} is a key that Windows keeps, and the reason is said");
    }
}

#[test]
fn the_reasons_are_not_one_sentence_for_all() {
    let said: std::collections::HashSet<&str> = KEPT.iter().filter_map(|text| why(true, &chord(text).key, chord(text).mods)).collect();
    assert!(said.len() >= 8, "a person is told which key it is: {said:?}");
}

#[test]
fn a_mac_refuses_none_of_them() {
    for text in KEPT {
        let chord = chord(text);
        assert_eq!(why(false, &chord.key, chord.mods), None, "{text} is no key that a Mac keeps in this way (`reserved` says what a Mac keeps)");
    }
}

#[test]
fn no_chord_of_the_pcs_own_table_is_one_that_windows_keeps() {
    for entry in ENTRIES {
        let Plan::Keys(binds) = &entry.plan else { continue };
        for bind in *binds {
            for text in bind.chords {
                let chord = chord(text);
                assert_eq!(why(true, &chord.key, chord.mods), None, "{}: {text} is in the table and would be refused", entry.id);
            }
        }
    }
}

#[test]
fn a_press_of_one_that_windows_keeps_is_refused_by_the_recorder_on_a_pc_and_is_a_chord_where_it_is_not() {
    for text in ["alt-tab", "alt-f4", "ctrl-alt-delete", "cmd-space"] {
        let press = crate::testkit::keys::parse(text).expect("a keystroke");
        match as_a_pc(|| edit::hear(&press, None)) {
            Heard::Refused(reason) => assert!(!reason.is_empty(), "{text}: the reason is said"),
            other => panic!("{text} on a PC is refused, and was heard as {other:?}"),
        }
        assert!(matches!(edit::hear(&press, None), Heard::Chord(_)), "{text} on a Mac is a key like another");
    }
}

#[test]
fn a_key_with_alt_or_control_that_windows_does_not_keep_is_still_a_chord_on_a_pc() {
    for text in ["ctrl-shift-j", "alt-shift-j", "ctrl-alt-j", "alt-left", "ctrl-pagedown", "f5", "shift-f10"] {
        let press = crate::testkit::keys::parse(text).expect("a keystroke");
        assert!(matches!(as_a_pc(|| edit::hear(&press, None)), Heard::Chord(_)), "{text} is a shortcut that a person may record on a PC");
    }
}

#[test]
fn a_chord_with_shift_costs_a_pane_nothing_on_a_pc_where_a_plain_control_or_alt_letter_does_and_a_mac_says_what_it_said() {
    let token = |text: &str| edit::Token::Chord(chord(text));
    as_a_pc(|| {
        for text in ["ctrl-j", "ctrl-t", "alt-j"] {
            assert!(edit::care(&token(text)).is_some(), "{text} is a key that a program in a pane is given");
        }
        for text in ["ctrl-shift-j", "ctrl-shift-i", "alt-shift-d"] {
            assert_eq!(edit::care(&token(text)), None, "{text} is one of the window's own keys on a PC, and no program in a pane is given it");
        }
    });
    // A Mac is as it was: Control with a letter, with Shift or without, is what a shell is given, and so is Option alone.
    for text in ["ctrl-j", "ctrl-shift-j", "alt-j"] {
        assert!(edit::care(&token(text)).is_some(), "{text}");
    }
}
