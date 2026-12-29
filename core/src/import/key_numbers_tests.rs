//! The numbers that a file of keys has in it: where tmux begins to number its windows, and the window or the tab that a key goes to. A hand
//! writes any number, and a sum of two of them may not fit in a word of 64 bits: what does not fit is no tab, as a number that is too far is none.

use super::keys::{KeyPlan, KeyRead, tab_id};
use super::*;

fn plan<'a>(read: &'a KeyRead, key: &str) -> &'a KeyPlan {
    read.plans.iter().find(|one| one.found.key == key).unwrap_or_else(|| panic!("no key {key:?} in {:?}", read.plans))
}

#[test]
fn a_window_that_tmux_goes_to_is_the_tab_of_that_number_counted_from_where_the_file_begins() {
    let read = tmux::keys("set -g base-index 1\nbind x select-window -t 3\nbind y select-window -t 1\nbind z select-window -t 0\n");
    assert_eq!(plan(&read, "C-b x").ours, tab_id(3), "{:?}", read.plans);
    assert_eq!(plan(&read, "C-b y").ours, tab_id(1), "{:?}", read.plans);
    assert!(!plan(&read, "C-b z").is_mapped(), "the window before the first is no tab: {:?}", read.plans);
}

#[test]
fn a_window_and_a_first_number_that_do_not_add_up_in_a_word_of_64_bits_are_no_tab() {
    for (base, window) in [("9223372036854775807", "-9223372036854775808"), ("-9223372036854775808", "9223372036854775807")] {
        let read = tmux::keys(&format!("set -g base-index {base}\nbind x select-window -t {window}\n"));
        let one = plan(&read, "C-b x");
        assert!(!one.is_mapped() && one.why.is_some(), "the first window is {base} and the key goes to {window}: {one:?}");
    }
}

#[test]
fn a_tab_of_wezterm_that_is_the_last_number_there_is_no_tab() {
    let read = wezterm::keys("local wezterm = require 'wezterm'\nlocal act = wezterm.action\nlocal config = wezterm.config_builder()\nconfig.keys = {\n  { key = 'a', mods = 'CMD', action = act.ActivateTab(9223372036854775807) },\n  { key = 'b', mods = 'CMD', action = act.ActivateTab(0) },\n}\nreturn config\n");
    assert_eq!(read.plans.len(), 2, "{:?}", read.plans);
    assert_eq!(read.mapped(), 1, "tab 0 of wezterm is the first, and the last number that there is is none: {:?}", read.plans);
    assert_eq!(read.plans.iter().find(|one| one.is_mapped()).and_then(|one| one.ours), tab_id(1), "{:?}", read.plans);
}
