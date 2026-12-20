//! The presses that Windows calls text on the layouts of the fixtures (`win_layout_fixtures_tests`): which keys are dead keys, and the mark that each types. A dead key makes an accent that waits for the letter that comes
//! after it, and the system says so with every press of it, whatever is held with it (`prefer_character_input` of the press, which GPUI reads off `ToUnicode`), which a window that takes text in its focus reads as text and no
//! chord. The cells of the fixtures do not say it (a dead key is the character of its mark there, as GPUI names it), so it is a table of its own. `windows_session_presses_tests` holds this table to what Windows says of the
//! layouts that a session has, and `app/win_text_presses_tests.rs` replays the presses of these keys through a window.

use super::chord::Mods;
use super::layout::POSITIONS;
use super::win_layout_fixtures_tests::layouts;
use gpui_kit::Keystroke;

/// The dead keys of each layout: `(layout, the legend of the key on a US keyboard, whether Shift is held, the mark that the press types)`. Alt with the key says what the key says, and so does Caps Lock, so a key that is
/// dead is dead with Alt and without it.
pub(crate) const DEAD: &[(&str, &str, bool, &str)] = &[
    // The acute accent is on the key of the US equals, with the grave accent under Shift; the circumflex is on the key of the US grave accent.
    ("German", "=", false, "\u{b4}"),
    ("German", "=", true, "`"),
    ("German", "`", false, "^"),
    // The circumflex and the diaeresis are on the key of the US left bracket.
    ("French", "[", false, "^"),
    ("French", "[", true, "\u{a8}"),
    // The tonos is on the key of the US semicolon, with the diaeresis under Shift; the diaeresis with the tonos is Shift and the key of the US `w`.
    ("Greek", ";", false, "\u{384}"),
    ("Greek", ";", true, "\u{a8}"),
    ("Greek", "w", true, "\u{385}"),
    // The tilde is on the key of the US grave accent, under Shift.
    ("Polish", "`", true, "~"),
];

/// The keys that are dead under AltGr (Control and Alt together, with no Shift), as `(layout, legend, the mark)`: AltGr types the tilde and the grave accent of a French keyboard, and the diaeresis with the tonos of a
/// Greek one, as accents.
pub(crate) const DEAD_UNDER_ALTGR: &[(&str, &str, &str)] = &[("French", "2", "~"), ("French", "7", "`"), ("Greek", ";", "\u{385}")];

/// A keystroke as a chord is written: the modifiers that are held in the table's order, then the key (`alt-shift-w`, `ctrl-alt-q`).
pub(crate) fn words(keystroke: &Keystroke) -> String {
    let held = &keystroke.modifiers;
    let mut parts = Vec::new();
    for (on, name) in [(held.control, "ctrl"), (held.alt, "alt"), (held.shift, "shift")] {
        if on {
            parts.push(name);
        }
    }
    parts.push(keystroke.key.as_str());
    parts.join("-")
}

/// The mark that a press of the key with this legend types as a dead key on the layout `who`, with Shift held or not; none where the key is no dead key.
pub(crate) fn dead_mark(who: &str, legend: &str, shift: bool) -> Option<&'static str> {
    DEAD.iter().find(|(name, key, held, _)| *name == who && *key == legend && *held == shift).map(|(_, _, _, mark)| *mark)
}

/// The mark that a press of the key with this legend and AltGr types as a dead key on the layout `who`; none where the key is no dead key under AltGr.
pub(crate) fn dead_mark_under_altgr(who: &str, legend: &str) -> Option<&'static str> {
    DEAD_UNDER_ALTGR.iter().find(|(name, key, _)| *name == who && *key == legend).map(|(_, _, mark)| *mark)
}

#[test]
fn the_dead_keys_are_keys_of_the_layouts_of_the_fixtures_and_a_sign_that_is_dead_arrives_as_its_mark() {
    let all = layouts();
    let place_of = |legend: &str| POSITIONS.iter().position(|(_, known)| *known == legend).unwrap_or_else(|| panic!("no key of the main block has the legend {legend}"));
    for (who, legend, shift, mark) in DEAD {
        let (_, _, layout) = all.iter().find(|(name, _, _)| name == who).unwrap_or_else(|| panic!("no fixture of the {who} layout"));
        let arrived = layout.delivered(place_of(legend), Mods { shift: *shift, ..Mods::NONE });
        // A letter keeps Shift in its name (the Greek `w` is `shift-w`), and a sign is named by what it types, which for a dead key is its mark.
        if !arrived.key.chars().all(|c| c.is_ascii_lowercase()) {
            assert_eq!(arrived.key, *mark, "{who}: the dead key of {legend} with Shift {shift} arrives as its mark");
        }
        assert!(mark.chars().all(|c| !c.is_alphanumeric()), "{who}: {mark:?} is a mark and no letter");
    }
    for (who, legend, mark) in DEAD_UNDER_ALTGR {
        assert!(all.iter().any(|(name, _, _)| name == who), "no fixture of the {who} layout");
        place_of(legend);
        assert!(mark.chars().all(|c| !c.is_alphanumeric()), "{who}: {mark:?} is a mark and no letter");
    }
}

#[test]
fn a_key_is_dead_by_the_table_and_by_nothing_else() {
    assert_eq!(dead_mark("German", "=", true), Some("`"));
    assert_eq!(dead_mark("Greek", "w", true), Some("\u{385}"));
    // The letter that is dead with Shift on a Greek keyboard is a letter without it, and the keys of a US keyboard are no dead keys.
    assert_eq!(dead_mark("Greek", "w", false), None);
    assert_eq!(dead_mark("US", "=", false), None);
    assert_eq!(dead_mark("Russian", "`", true), None);
    assert_eq!(dead_mark_under_altgr("French", "2"), Some("~"));
    assert_eq!(dead_mark_under_altgr("German", "2"), None);
}

#[test]
fn a_press_is_written_as_a_chord_is_with_its_modifiers_in_the_order_of_the_table() {
    let press = |control, alt, shift, key: &str| Keystroke { modifiers: gpui_kit::Modifiers { control, alt, shift, ..gpui_kit::Modifiers::none() }, key: key.to_string(), key_char: None };
    assert_eq!(words(&press(false, true, true, "w")), "alt-shift-w");
    assert_eq!(words(&press(true, true, false, "q")), "ctrl-alt-q");
    assert_eq!(words(&press(true, false, true, "]")), "ctrl-shift-]");
    assert_eq!(words(&press(false, false, false, "a")), "a");
}
