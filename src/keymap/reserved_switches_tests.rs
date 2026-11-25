//! What the system says of its own shortcuts (`reserved/switches.rs`, b3789): a shortcut that the person switched off in System Settings holds nothing, one that they gave other keys holds those and not the ones
//! it shipped on, one that the system says nothing of is as it ships, and a shortcut with no switch is held whatever the list says. The system's list is data here, written the way a Mac writes it; what the Keyboard
//! page does with it is read in `settings_ui/window_tests/keyboard_reserved.rs`.

use super::chord::Chord;
use super::reserved::switches::{Switch, chord_of};
use super::reserved::{numbers, owner_among};

fn chord(words: &str) -> Chord {
    Chord::parse(words).unwrap_or_else(|| panic!("{words} is no chord"))
}

fn off(number: u16) -> Switch {
    Switch { number, on: false, keys: None }
}

fn on(number: u16) -> Switch {
    Switch { number, on: true, keys: None }
}

fn moved(number: u16, code: u16, flags: u32) -> Switch {
    Switch { number, on: true, keys: Some((code, flags)) }
}

/// The flags of the system's third number for Command alone, and for Control and Option.
const COMMAND: u32 = 1_048_576;
const CONTROL_OPTION: u32 = 786_432;

#[test]
fn a_shortcut_that_the_person_switched_off_holds_nothing_and_the_others_still_do() {
    // The preferences of a Mac whose owner turned off Spotlight and the file search window: the entries 64 and 65 with `enabled` false.
    let said = [off(64), off(65)];
    assert_eq!(owner_among(&said, &chord("cmd-space")), None);
    assert_eq!(owner_among(&said, &chord("alt-cmd-space")), None);
    assert_eq!(owner_among(&said, &chord("cmd-shift-3")), Some("a screenshot of the screen"), "the screenshots are on");
    assert_eq!(owner_among(&said, &chord("cmd-tab")), Some("switching between apps"), "the app switcher has no switch to turn it off");
    assert_eq!(owner_among(&[off(61)], &chord("cmd-space")), Some("Spotlight"), "the entry of another shortcut changes nothing here");
    // A Mac keeps the keys of a shortcut that is off in its entry, so the entry says off and still names the keys: off wins.
    let kept = [Switch { number: 64, on: false, keys: Some((49, COMMAND)) }];
    assert_eq!(owner_among(&kept, &chord("cmd-space")), None, "the keys that an entry that is off still names hold nothing");
}

#[test]
fn a_shortcut_that_the_person_moved_holds_its_new_keys_and_not_the_ones_it_shipped_on() {
    // The same Mac: the shortcut that picks the next input source (61) is on Command-Space (key code 49) and not on Control-Option-Space.
    let said = [off(64), moved(61, 49, COMMAND)];
    assert_eq!(owner_among(&said, &chord("cmd-space")), Some("switching the keyboard language"), "Command-Space is the language switch's now, and Spotlight's no more");
    assert_eq!(owner_among(&said, &chord("ctrl-alt-space")), None, "it left the keys it shipped on");
    assert_eq!(owner_among(&said, &chord("ctrl-space")), Some("switching the keyboard language"), "the one that picks the previous source was not touched");
}

#[test]
fn a_shortcut_that_the_system_says_nothing_of_or_says_is_on_with_no_keys_is_as_it_ships() {
    assert_eq!(owner_among(&[], &chord("cmd-space")), Some("Spotlight"));
    assert_eq!(owner_among(&[], &chord("ctrl-alt-space")), Some("switching the keyboard language"));
    // The entries 79 and 81 are `enabled` with no `value` at all in the preferences of a Mac that never changed them.
    let said = [on(79), on(81)];
    assert_eq!(owner_among(&said, &chord("ctrl-left")), Some("moving to the Space on the left"));
    assert_eq!(owner_among(&said, &chord("ctrl-right")), Some("moving to the Space on the right"));
    assert_eq!(owner_among(&said, &chord("cmd-h")), None, "and a chord that nothing holds is free");
}

#[test]
fn a_shortcut_moved_to_a_key_that_has_no_name_here_leaves_its_old_keys_and_holds_no_chord_that_can_be_asked_of() {
    let said = [moved(64, 250, COMMAND)];
    assert_eq!(owner_among(&said, &chord("cmd-space")), None, "Spotlight is not on Command-Space any more");
    assert_eq!(chord_of(250, COMMAND), None);
}

#[test]
fn the_numbers_of_the_list_are_one_for_each_shortcut_that_has_a_switch() {
    let mut seen: Vec<u16> = Vec::new();
    for number in numbers() {
        assert!(!seen.contains(&number), "{number} is there twice");
        seen.push(number);
    }
    assert!(seen.len() >= 10, "{} numbers: most of the list has a switch", seen.len());
}

#[test]
fn the_key_codes_and_flags_that_the_system_writes_are_the_chords_that_the_keymap_writes() {
    // Each value is what a Mac has in its preferences for the shortcut beside it (the key code, then the flags of the modifiers as the system writes them).
    for (code, flags, words) in [
        (49, 1_048_576, "cmd-space"),
        (49, 1_572_864, "alt-cmd-space"),
        (49, 262_144, "ctrl-space"),
        (49, CONTROL_OPTION, "ctrl-alt-space"),
        (20, 1_179_648, "cmd-shift-3"),
        (20, 1_441_792, "ctrl-cmd-shift-3"),
        (21, 1_179_648, "cmd-shift-4"),
        (21, 1_441_792, "ctrl-cmd-shift-4"),
        (126, 262_144, "ctrl-up"),
        (125, 262_144, "ctrl-down"),
        (2, 1_572_864, "alt-cmd-d"),
        (50, 1_048_576, "cmd-`"),
        (44, 1_179_648, "cmd-shift-/"),
    ] {
        assert_eq!(chord_of(code, flags), Some(chord(words)), "code {code} with flags {flags}");
    }
}
