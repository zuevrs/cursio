//! The key that a Mac calls Command, in the palette (`⌘↵` splits the row that is lit, `⌘⌫` deletes the look that is lit): Command on a Mac and on Linux, and Control on a PC,
//! where the Windows key belongs to the system and is not a key a person holds to ask for a split. The words that the foot says for these keys come from the key map
//! (`keymap::live::chord_or`), so a PC's words are written there and not a second time here.

use crate::keymap::live::{chord_or, mac_only};
use crate::keymap::windows::{secondary_alone, secondary_as, windows_keys};
use gpui_kit::Modifiers;

/// Whether the key that a Mac calls Command is held alone, with no Shift, Option or Alt and not the key that the other system takes for it (Command there, Control on a PC;
/// `windows::secondary_alone`): the keys that the library's field binds for itself (`⌘⌫` deletes to the start of the line, `Ctrl+Backspace` a word) are taken from it only for
/// this chord.
pub(super) fn alone(modifiers: &Modifiers) -> bool {
    secondary_alone(modifiers)
}

/// What an Enter asks of the palette: the row is copied (`⇧↵`), or it is run, split when Command is held and in the other form when Option or Alt is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Enter {
    Copy,
    Run { alternate: bool, other: bool },
}

/// What the Enter that is pressed with `modifiers` asks. Command with Shift is a split, as it is on a Mac: only Shift alone copies.
pub(super) fn enter(modifiers: &Modifiers) -> Enter {
    enter_as(windows_keys(), modifiers)
}

fn enter_as(pc: bool, modifiers: &Modifiers) -> Enter {
    let command = secondary_as(pc, modifiers);
    if modifiers.shift && !command { Enter::Copy } else { Enter::Run { alternate: command, other: modifiers.alt } }
}

/// The keys that split the row that is lit: `⌘↵`, and on a PC `Ctrl+Enter`.
pub(super) fn split() -> &'static str {
    chord_or("\u{2318}\u{21b5}", "ctrl-enter")
}

/// The keys that start the other form of an agent: `⌥↵`, and on a PC `Alt+Enter`.
pub(super) fn other_form() -> &'static str {
    chord_or("\u{2325}\u{21b5}", "alt-enter")
}

/// The keys that copy what the row stands for: `⇧↵`, and on a PC `Shift+Enter`.
pub(super) fn copy() -> &'static str {
    chord_or("\u{21e7}\u{21b5}", "shift-enter")
}

/// The keys that delete the look that is lit: `⌘⌫`, and on a PC `Ctrl+Backspace`.
pub(super) fn delete() -> &'static str {
    chord_or("\u{2318}\u{232b}", "ctrl-backspace")
}

/// The keys that pick the chip at `place` under the field (the first is 0): Control and the number, `⌃1`. A PC has none: there Control and a number is Go to tab, which the window binds
/// (`keymap::live::tab_keys`), so its chips are picked with the pointer or by typing their prefix, and no tooltip promises a key that another job holds.
pub(super) fn chip(place: usize) -> Option<&'static str> {
    match place {
        0 => mac_only("\u{2303}1"),
        1 => mac_only("\u{2303}2"),
        2 => mac_only("\u{2303}3"),
        3 => mac_only("\u{2303}4"),
        4 => mac_only("\u{2303}5"),
        5 => mac_only("\u{2303}6"),
        6 => mac_only("\u{2303}7"),
        7 => mac_only("\u{2303}8"),
        8 => mac_only("\u{2303}9"),
        _ => None,
    }
}

/// The keys that turn the chip at `place` (the first is 0) of the words of the Threads under the field: Option and its number, `\u{2325}1`, and on a PC `Alt+1`; with Shift they turn it the other way.
/// Control and a number is a chip of the prefixes on a Mac and Go to tab on a PC, so the filters have the keys that are free on both.
pub(super) fn filter(place: usize) -> Option<&'static str> {
    Some(match place {
        0 => chord_or("\u{2325}1", "alt-1"),
        1 => chord_or("\u{2325}2", "alt-2"),
        2 => chord_or("\u{2325}3", "alt-3"),
        3 => chord_or("\u{2325}4", "alt-4"),
        4 => chord_or("\u{2325}5", "alt-5"),
        _ => return None,
    })
}

/// The keys that turn every filter off: Option and 0, and on a PC `Alt+0`.
pub(super) fn filters_off() -> &'static str {
    chord_or("\u{2325}0", "alt-0")
}

/// Whether Control and a number picks a chip in this window: where a chip has the keys that say so (`chip`), the tooltip and the key are one rule.
pub(super) fn chips_by_number() -> bool {
    chip(0).is_some()
}

/// The key that completes a typed path with the row that is lit: `⇥`, and on a PC `Tab`.
pub(super) fn tab() -> &'static str {
    chord_or("\u{21e5}", "tab")
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::keymap::chord::Chord;

    fn keys(control: bool, alt: bool, shift: bool, platform: bool) -> Modifiers {
        Modifiers { control, alt, shift, platform, function: false }
    }

    #[test]
    fn enter_splits_with_command_copies_with_shift_alone_and_starts_the_other_form_with_alt() {
        for pc in [false, true] {
            let command = |shift: bool, alt: bool| if pc { keys(true, alt, shift, false) } else { keys(false, alt, shift, true) };
            assert_eq!(enter_as(pc, &Modifiers::none()), Enter::Run { alternate: false, other: false }, "pc {pc}");
            assert_eq!(enter_as(pc, &command(false, false)), Enter::Run { alternate: true, other: false }, "pc {pc}: Command splits");
            assert_eq!(enter_as(pc, &command(true, false)), Enter::Run { alternate: true, other: false }, "pc {pc}: Command and Shift still split");
            assert_eq!(enter_as(pc, &command(false, true)), Enter::Run { alternate: true, other: true }, "pc {pc}: Command and Alt split the other form");
            assert_eq!(enter_as(pc, &keys(false, false, true, false)), Enter::Copy, "pc {pc}: Shift alone copies");
            assert_eq!(enter_as(pc, &keys(false, true, false, false)), Enter::Run { alternate: false, other: true }, "pc {pc}: Alt alone is the other form");
        }
        // The key of the other system does nothing there: Control on a Mac keeps its meaning of before, and the Windows key on a PC is no split.
        assert_eq!(enter_as(false, &keys(true, false, false, false)), Enter::Run { alternate: false, other: false });
        assert_eq!(enter_as(true, &keys(false, false, false, true)), Enter::Run { alternate: false, other: false });
    }

    #[test]
    fn the_foot_says_a_mac_s_glyphs_byte_for_byte_in_the_window_of_a_test() {
        assert_eq!((split(), other_form(), copy(), delete()), ("\u{2318}\u{21b5}", "\u{2325}\u{21b5}", "\u{21e7}\u{21b5}", "\u{2318}\u{232b}"));
    }

    #[test]
    fn the_words_a_pc_says_are_the_ones_the_key_map_writes_for_the_chords_the_palette_takes() {
        // What the key map writes of the chords that `enter` and `alone` take on a PC: the foot says these words, so a chord that the key map cannot read would say a Mac's glyph.
        for (chord, words) in [("ctrl-enter", "Ctrl+Enter"), ("alt-enter", "Alt+Enter"), ("shift-enter", "Shift+Enter"), ("ctrl-backspace", "Ctrl+Backspace")] {
            assert_eq!(Chord::parse(chord).map(|chord| chord.pc_words()).as_deref(), Some(words));
        }
    }
}
