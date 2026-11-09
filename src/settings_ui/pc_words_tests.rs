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
    assert_eq!(numbers_row().1, "Hold \u{2318} for a moment and the first nine tabs show the number of the key that goes to them");
    as_a_pc(|| {
        assert_eq!(numbers_row().1, "Hold Ctrl for a moment and the first nine tabs show the number of the key that goes to them");
        assert!(!has_a_macs_key(numbers_row().1));
    });
}

/// The PC's line is the one that `os_words` has for it (`s6` of the system look, which met this test in r232): the click on the icon, with no Option key in it. This pin said
/// "nothing" before; the line is there and names no Mac key, which `the_keys_that_settings_tells_on_a_pc_are_a_pcs_words` pins for every line.
#[test]
fn the_menu_bar_icon_row_says_the_option_click_on_a_mac_and_a_plain_click_on_a_pc() {
    assert_eq!(menu_bar_about(), "\u{2325}-click shows or hides the window");
    as_a_pc(|| assert_eq!(menu_bar_about(), "A click on it shows or hides the window"));
}

#[test]
fn the_keys_that_settings_tells_on_a_pc_are_a_pcs_words() {
    as_a_pc(|| {
        let said = [
            numbers_row().1,
            menu_bar_about(),
            super::visits::back_keys(),
            super::visits::forward_keys(),
            crate::typeahead::words::about(),
        ];
        for line in said {
            assert!(!has_a_macs_key(line), "{line}");
        }
    });
}
