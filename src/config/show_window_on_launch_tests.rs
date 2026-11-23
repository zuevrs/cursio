//! `show_window_on_launch` (b3493, after Rex Beta's `Show window on launch`): whether the window is put on the screen when Cursio starts. It is on unless the file says off, the template names it
//! at its default among the keys at the top, the reference says what off does and what it leaves alone, and the switch of Settings, General writes it both ways.

use super::*;

const REFERENCE: &str = include_str!("../../docs/REFERENCE.md");

#[test]
fn the_template_names_the_key_at_its_default_among_the_keys_at_the_top() {
    let line = "# show_window_on_launch = true";
    assert_eq!(TEMPLATE.lines().filter(|template| *template == line).count(), 1, "{line}");
    let at = |key: &str| TEMPLATE.lines().position(|line| line.starts_with(key)).expect(key);
    assert!(at("# trackpad_gestures") < at(line), "it follows the keys of what the window listens to");
    assert!(at(line) < at("# [font]"), "and it is a key of the top, which a table's header would take away from the top if it stood under one");
    let read = Config::parse(&format!("{}\n", &line[2..])).expect("the template's own line");
    assert!(read.show_window_on_launch, "the template names it at its default: {line}");
}

#[test]
fn the_reference_says_what_off_does_and_that_the_first_start_and_a_pc_open_the_window_anyway() {
    let row = REFERENCE.lines().find(|line| line.starts_with("| `show_window_on_launch` |")).expect("the table has a row for show_window_on_launch");
    for word in ["`true`", "background", "welcome", "PC"] {
        assert!(row.contains(word), "the row does not say {word}: {row}");
    }
}

#[test]
fn the_window_opens_at_the_start_unless_the_file_says_off() {
    assert!(Config::default().show_window_on_launch);
    assert!(Config::parse("").expect("an empty file").show_window_on_launch);
    assert!(Config::parse("show_window_on_launch = true\n").expect("a file of the test").show_window_on_launch);
    assert!(!Config::parse("show_window_on_launch = false\n").expect("a file of the test").show_window_on_launch);
}

#[test]
fn the_switch_writes_the_key_both_ways_and_leaves_the_rest_of_the_file_alone() {
    use crate::config_edit::{Pick, apply};
    let off = apply("font_size = 15\n", &Pick::ShowWindowOnLaunch(false).changes()).expect("a file of the test");
    assert!(off.contains("show_window_on_launch = false") && off.contains("font_size = 15"), "{off}");
    let on = apply(&off, &Pick::ShowWindowOnLaunch(true).changes()).expect("a file of the test");
    assert!(on.contains("show_window_on_launch = true") && !on.contains("show_window_on_launch = false") && on.contains("font_size = 15"), "{on}");
}
