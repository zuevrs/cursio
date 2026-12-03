//! The lines of Settings that tell a person a key, said as a PC's window says them (k1 of `build205_win_native_keys`): a Mac's are the ones that were always there and are
//! pinned beside, and a PC never reads the Mac's Command, Option, Shift or Control glyphs in them. The window of a test is a Mac's unless the body says it is a PC's
//! (`keymap::windows::as_a_pc`).

use super::rail_page::numbers_row;
use super::terminal_page::menu_bar_about;
use crate::keymap::windows::as_a_pc;

fn has_a_macs_key(text: &str) -> bool {
    text.chars().any(|ch| "\u{2318}\u{2325}\u{21e7}\u{2303}".contains(ch))
}

#[test]
fn the_row_of_the_tab_numbers_tells_a_person_to_hold_the_key_of_the_system() {
    // MENDED (b4532, rule 8): the line was pinned whole and ended on `them` alone at 860 points; it is shorter, and what stays pinned is the logic: the key that it names is the system's own.
    assert!(numbers_row().1.starts_with("Hold \u{2318} for a moment"), "{}", numbers_row().1);
    as_a_pc(|| {
        assert!(numbers_row().1.starts_with("Hold Ctrl for a moment"), "{}", numbers_row().1);
        assert!(!has_a_macs_key(numbers_row().1));
    });
}

/// The PC's line is the one that `os_words` has for it (`s6` of the system look, which met this test in r232): what the icon does, with no Option key in it. This pin said
/// "nothing" before; the line is there and names no Mac key, which `the_keys_that_settings_tells_on_a_pc_are_a_pcs_words` pins for every line.
// Mended to the NEW fact (build300, item 1): the icon of the program stands in the tray on a PC (`tray.rs`), so the row is the `Tray icon`, its line says that closing the window keeps the
// program running and what a click and a right click on the icon do (the line was "A click on it shows or hides the window" while the row was hidden on Windows), and the words that find it
// say the notification area.
#[test]
fn the_menu_bar_icon_row_says_the_option_click_on_a_mac_and_the_tray_on_a_pc() {
    use super::terminal_page::{menu_bar_title, menu_bar_words};
    assert_eq!((menu_bar_title(), menu_bar_about(), menu_bar_words()), ("Menu bar icon", "\u{2325}-click shows or hides the window", "tray status bar menu list"));
    as_a_pc(|| {
        assert_eq!(menu_bar_title(), "Tray icon");
        assert_eq!(menu_bar_about(), "Closing the window keeps Cursio running. Click the icon to bring it back, right-click for its menu");
        assert!(menu_bar_words().contains("notification area") && menu_bar_words().contains("taskbar"), "a PC finds it by where it keeps such an icon");
    });
}

#[test]
fn the_keys_that_settings_tells_on_a_pc_are_a_pcs_words() {
    as_a_pc(|| {
        let said = [
            numbers_row().1,
            menu_bar_about(),
            super::visits::back_keys(),
            super::visits::forward_keys(),
            crate::keymap::typeahead_keys::about(),
        ];
        for line in said {
            assert!(!has_a_macs_key(line), "{line}");
        }
    });
}
