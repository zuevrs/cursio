//! The keys of the browser panel on a PC (k2 of `build205_win_native_keys`): the keys that a Mac holds Command for are Control's on a PC, and Back and Forward are Alt with the
//! arrows there. These are the decisions (`page_key`, `history_of`), which are data and run on every system; the Mac's side of them is what the window tests of the panel press
//! (`keys_tests`), and they are not run here. The Russian keyboard is the first one asked: a letter arrives as its Latin key on it, and a sign arrives as what the key types.

use super::*;
use crate::keymap::chord::Mods;
use crate::keymap::layout::{Layout, POSITIONS};
use crate::keymap::win_layout_fixtures_tests::layouts;
use gpui_kit::Modifiers;

fn held(control: bool, alt: bool, shift: bool, platform: bool) -> Modifiers {
    Modifiers { control, alt, shift, platform, function: false }
}

fn layout(who: &str) -> Layout {
    layouts().into_iter().find(|(name, _, _)| *name == who).unwrap_or_else(|| panic!("no layout {who}")).2
}

/// The key that arrives when the key that is drawn `legend` on a US keyboard is pressed on `layout` with Control held.
fn arrives_with_control(layout: &Layout, legend: &str) -> String {
    let place = POSITIONS.iter().position(|(_, drawn)| *drawn == legend).unwrap_or_else(|| panic!("no key {legend}"));
    layout.delivered(place, Mods { ctrl: true, ..Mods::NONE }).key
}

fn control() -> Modifiers {
    held(true, false, false, false)
}

#[test]
fn on_a_russian_keyboard_control_with_the_key_of_each_letter_is_what_the_page_has_and_the_full_stop_gives_the_keyboard_back() {
    let layout = layout("Russian");
    // What each key of the letters of the panel arrives as on a Russian keyboard, and what the page makes of it.
    for (legend, what) in [
        ("l", PageKey::Address),
        ("r", PageKey::Reload),
        ("v", PageKey::Paste),
        ("c", PageKey::Copy),
        ("x", PageKey::Cut),
        ("a", PageKey::Edit),
        ("z", PageKey::Edit),
        ("y", PageKey::Edit),
    ] {
        let arrived = arrives_with_control(&layout, legend);
        assert_eq!(arrived, legend, "a letter is named by its Latin key on a Russian keyboard");
        assert_eq!(page_key(true, Some(&layout), &arrived, &control()), Some(what), "Ctrl and the key of {legend}");
    }
    // The key of the full stop of a US keyboard types ю: that is the sign's own place, and Ctrl+ю is what arrives.
    let arrived = arrives_with_control(&layout, ".");
    assert_eq!(arrived, "ю");
    assert_eq!(page_key(true, Some(&layout), &arrived, &control()), Some(PageKey::ToTerminal), "Ctrl and the key of the full stop");
    // And the key that types the full stop there (the slash key of a US keyboard) is the other way to it.
    assert_eq!(arrives_with_control(&layout, "/"), ".");
    assert_eq!(page_key(true, Some(&layout), ".", &control()), Some(PageKey::ToTerminal));
    // The key of the comma is not it, and a window that knows no layout reads the full stop as written.
    assert_eq!(page_key(true, Some(&layout), &arrives_with_control(&layout, ","), &control()), None);
    assert_eq!(page_key(true, None, "ю", &control()), None);
    assert_eq!(page_key(true, None, ".", &control()), Some(PageKey::ToTerminal));
}

#[test]
fn on_every_keyboard_the_key_that_stands_for_the_full_stop_gives_the_keyboard_back() {
    for (who, _, layout) in layouts() {
        let place = POSITIONS.iter().position(|(_, drawn)| *drawn == ".").expect("a key");
        let arrived = layout.delivered(place, Mods { ctrl: true, ..Mods::NONE }).key;
        // A key that arrives as a letter of the Latin alphabet is another key's (a Dvorak keyboard has `e` there), and the keymap leaves it to that key.
        let latin = arrived.chars().any(|c| c.is_ascii_alphabetic());
        assert_eq!(page_key(true, Some(&layout), &arrived, &control()) == Some(PageKey::ToTerminal), !latin, "{who}: Ctrl and the key of the full stop arrives as {arrived:?}");
    }
}

#[test]
fn on_a_pc_control_has_what_command_has_on_a_mac_and_the_brackets_are_not_the_pages_history() {
    // The decision as the window asks it, for each system: the key, then the modifiers that are held.
    let (control, command) = (held(true, false, false, false), held(false, false, false, true));
    for (key, pc, mac) in [
        (".", PageKey::ToTerminal, PageKey::ToTerminal),
        ("l", PageKey::Address, PageKey::Address),
        ("r", PageKey::Reload, PageKey::Reload),
        ("v", PageKey::Paste, PageKey::Paste),
        ("c", PageKey::Copy, PageKey::Copy),
        ("x", PageKey::Cut, PageKey::Cut),
        ("a", PageKey::Edit, PageKey::Edit),
        ("z", PageKey::Edit, PageKey::Edit),
        ("left", PageKey::Edit, PageKey::Edit),
        ("backspace", PageKey::Edit, PageKey::Edit),
    ] {
        assert_eq!(page_key(true, None, key, &control), Some(pc), "a PC: Ctrl and {key}");
        assert_eq!(page_key(false, None, key, &command), Some(mac), "a Mac: Command and {key}");
        assert_eq!(page_key(true, None, key, &command), None, "a PC: the Windows key is not it for {key}");
        assert_eq!(page_key(false, None, key, &control), None, "a Mac: Control is the page's for {key}");
        assert_eq!(page_key(true, None, key, &Modifiers::none()), None, "{key} alone is the page's");
    }
    // The brackets are the history on a Mac, and on a PC they are the page's own.
    assert_eq!(page_key(false, None, "[", &command), Some(PageKey::Back));
    assert_eq!(page_key(false, None, "]", &command), Some(PageKey::Forward));
    assert_eq!(page_key(true, None, "[", &control), None);
    assert_eq!(page_key(true, None, "]", &control), None);
    // Redo is Ctrl+Y on a PC and has no Command key on a Mac (Shift-Command-Z is the `z` above).
    assert_eq!(page_key(true, None, "y", &control), Some(PageKey::Edit));
    assert_eq!(page_key(false, None, "y", &command), None);
    // The other modifiers that are held beside the secondary one do not take the key away from it, as the Mac's handler always let them be.
    assert_eq!(page_key(true, None, "z", &held(true, false, true, false)), Some(PageKey::Edit), "Ctrl+Shift+Z");
    assert_eq!(page_key(false, None, "z", &held(false, false, true, true)), Some(PageKey::Edit), "Shift-Command-Z");
}

#[test]
fn a_pcs_back_and_forward_are_alt_with_the_arrows_a_macs_are_the_next_and_previous_pane_and_the_other_moves_are_the_panes() {
    use History::{Back, Forward};
    assert_eq!(history_of(false, PaneStep::Previous), Some(Back));
    assert_eq!(history_of(false, PaneStep::Next), Some(Forward));
    assert_eq!(history_of(true, PaneStep::Left), Some(Back));
    assert_eq!(history_of(true, PaneStep::Right), Some(Forward));
    // The moves that are not the history's stay the panes': on a PC the next and the previous pane are `Ctrl+Shift+]` and `Ctrl+Shift+[`, which no browser reads as its own.
    assert_eq!(history_of(true, PaneStep::Next), None);
    assert_eq!(history_of(true, PaneStep::Previous), None);
    assert_eq!(history_of(false, PaneStep::Left), None);
    assert_eq!(history_of(false, PaneStep::Right), None);
    assert_eq!(Back.cmd(), Cmd::Back);
    assert_eq!(Forward.cmd(), Cmd::Forward);
}

#[test]
fn the_arrows_of_the_history_are_the_chords_that_the_windows_table_binds_to_the_moves_to_the_pane_at_the_left_and_the_right() {
    // `history_of` is asked from the handlers of these two commands, so a chord of the table that moved would leave the history on a key that does nothing.
    assert_eq!(crate::keymap::windows::home_chords("focus-pane-left"), ["alt-left"]);
    assert_eq!(crate::keymap::windows::home_chords("focus-pane-right"), ["alt-right"]);
}
