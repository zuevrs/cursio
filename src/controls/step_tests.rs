//! The one rule of Home, End and the page keys for a list (`step`), and which keys a list under a text field takes from the field (`list_key_as`).

use super::*;
use gpui_kit::Modifiers;

fn held(control: bool, platform: bool, shift: bool, alt: bool) -> Modifiers {
    Modifiers { control, platform, shift, alt, ..Modifiers::default() }
}

#[test]
fn home_and_end_go_to_the_ends_and_the_pages_stop_at_them() {
    // (from, key, len, page, to)
    for (from, key, len, page, to) in [
        (4, "home", 25, 10, 0),
        (4, "end", 25, 10, 24),
        (0, "home", 25, 10, 0),
        (24, "end", 25, 10, 24),
        (4, "pagedown", 25, 10, 14),
        (20, "pagedown", 25, 10, 24),
        (24, "pagedown", 25, 10, 24),
        (14, "pageup", 25, 10, 4),
        (4, "pageup", 25, 10, 0),
        (0, "pageup", 25, 10, 0),
        (0, "pagedown", 25, 8, 8),
        // A place past the end is the last place.
        (99, "pageup", 25, 10, 14),
        (99, "home", 25, 10, 0),
        (99, "end", 25, 10, 24),
        // A list of one or of none has the place 0 only.
        (0, "end", 1, 10, 0),
        (0, "pagedown", 1, 10, 0),
        (0, "end", 0, 10, 0),
        (5, "home", 0, 10, 0),
        (5, "pagedown", 0, 10, 0),
    ] {
        assert_eq!(step(from, key, len, page), to, "{key} from {from} in {len} places, a page of {page}");
    }
}

#[test]
fn a_key_that_is_not_an_end_or_a_page_leaves_the_place_where_it_was() {
    for key in ["up", "down", "left", "right", "enter", "tab", "escape", "a", ""] {
        assert_eq!(step(7, key, 25, PAGE), 7, "{key} is the list's own, not this rule's");
    }
}

#[test]
fn the_arrows_come_round_and_the_ends_do_not() {
    assert_eq!(walk("down", 24, 25, false), Some(0), "the arrow of the last place comes round");
    assert_eq!(step(24, "end", 25, PAGE), 24, "End of the last place stays");
    assert_eq!(step(0, "pageup", 25, PAGE), 0, "a page back from the first place stays");
}

#[test]
fn a_list_under_a_field_takes_control_home_and_end_on_a_pc_and_command_up_and_down_on_a_mac() {
    let control = held(true, false, false, false);
    let command = held(false, true, false, false);
    assert_eq!(list_key_as(true, "home", &control), Some("home"));
    assert_eq!(list_key_as(true, "end", &control), Some("end"));
    assert_eq!(list_key_as(false, "up", &command), Some("home"));
    assert_eq!(list_key_as(false, "down", &command), Some("end"));
    // The chord of the other system is not this one's: on a PC Control and Up is the field's, on a Mac Command and Home is.
    assert_eq!(list_key_as(true, "up", &control), None);
    assert_eq!(list_key_as(true, "down", &control), None);
    assert_eq!(list_key_as(false, "home", &command), None);
    assert_eq!(list_key_as(false, "end", &command), None);
    // The modifier that is the other system's secondary is not the secondary: Control on a Mac, the Windows key on a PC.
    assert_eq!(list_key_as(false, "home", &control), None);
    assert_eq!(list_key_as(false, "up", &control), None);
    assert_eq!(list_key_as(true, "home", &command), None);
}

#[test]
fn a_field_keeps_its_own_home_and_end_and_every_chord_that_is_not_the_lists() {
    for pc in [true, false] {
        let bare = held(false, false, false, false);
        for key in ["home", "end", "up", "down", "left", "right", "enter", "tab", "a"] {
            assert_eq!(list_key_as(pc, key, &bare), None, "{key} alone is the field's (pc {pc})");
        }
        // Shift makes a selection and Alt moves by a word: both stay with the field.
        let secondary = if pc { held(true, false, false, false) } else { held(false, true, false, false) };
        let key = if pc { "home" } else { "up" };
        assert_eq!(list_key_as(pc, key, &secondary), Some("home"), "the chord itself (pc {pc})");
        let with_shift = Modifiers { shift: true, ..secondary };
        let with_alt = Modifiers { alt: true, ..secondary };
        assert_eq!(list_key_as(pc, key, &with_shift), None, "Shift selects to the start of the text (pc {pc})");
        assert_eq!(list_key_as(pc, key, &with_alt), None, "(pc {pc})");
    }
}

#[test]
fn the_page_keys_alone_are_the_lists_and_a_page_key_with_a_modifier_is_not() {
    let function = Modifiers { function: true, ..Modifiers::default() };
    for pc in [true, false] {
        assert_eq!(list_key_as(pc, "pageup", &held(false, false, false, false)), Some("pageup"));
        assert_eq!(list_key_as(pc, "pagedown", &held(false, false, false, false)), Some("pagedown"));
        assert_eq!(list_key_as(pc, "pagedown", &function), Some("pagedown"), "a Mac sets Function on the page keys");
        assert_eq!(list_key_as(pc, "pagedown", &held(false, false, true, false)), None, "Shift and a page key selects");
        assert_eq!(list_key_as(pc, "pageup", &held(true, false, false, false)), None);
        assert_eq!(list_key_as(pc, "pageup", &held(false, true, false, false)), None);
        assert_eq!(list_key_as(pc, "pageup", &held(false, false, false, true)), None);
    }
}
