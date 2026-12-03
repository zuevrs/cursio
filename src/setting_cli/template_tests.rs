//! The settings that `cursio setting` lists are the ones of the file that this system writes: the template of a Mac and of a Linux is `TEMPLATE`, and the one of a Windows has the keys that only a Mac has
//! left out. A list that was read from `TEMPLATE` on a PC named keys that do nothing there, in a Mac's words.

use super::*;
use std::borrow::Cow;

fn keys(list: &[Candidate]) -> Vec<&'static str> {
    list.iter().map(|one| one.key).collect()
}

#[test]
fn a_text_that_is_there_for_the_life_of_the_program_is_kept_as_it_is_and_one_that_was_made_is_kept_whole() {
    static THERE: &str = "# a sample\nglass = true\n";
    assert!(std::ptr::eq(for_the_life_of_the_program(Cow::Borrowed(THERE)), THERE), "the same bytes, and not a copy of them");
    let made: &'static str = for_the_life_of_the_program(Cow::Owned(THERE.to_string()));
    assert_eq!(made, THERE, "a text that was made for the run is the same text, kept for as long as the program lives");
}

#[test]
fn a_mac_and_a_linux_are_given_the_template_itself_and_no_copy_of_it() {
    assert!(matches!(config::template_for(false), Cow::Borrowed(text) if text == config::TEMPLATE));
    if !cfg!(windows) {
        assert!(matches!(config::template(), Cow::Borrowed(text) if text == config::TEMPLATE), "a program that is not on Windows asks for it");
    }
}

#[test]
fn a_windows_is_listed_from_the_template_that_is_made_for_it_without_the_keys_that_only_a_mac_has() {
    let mac = parse(config::TEMPLATE);
    let windows = parse(for_the_life_of_the_program(config::template_for(true)));
    for only_a_mac in ["glass", "pane_glass", "interface_style", "font_smoothing", "secure_keyboard_entry", "swap_ctrl_cmd", "display_p3"] {
        assert!(keys(&mac).contains(&only_a_mac), "{only_a_mac} is a setting of the Mac's template");
        assert!(!keys(&windows).contains(&only_a_mac), "{only_a_mac} does nothing on Windows and is not listed there");
    }
    assert!(keys(&windows).contains(&"theme") && keys(&windows).contains(&"ui_scale") && windows.len() > 100, "what a PC has stays: {} settings", windows.len());
    assert!(windows.len() < mac.len(), "the list of a PC is shorter than the list of a Mac");
}
