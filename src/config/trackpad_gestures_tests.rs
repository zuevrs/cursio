//! `trackpad_gestures` (b3489, after Rex Beta's `Use trackpad gestures`): the one switch over every gesture of the trackpad that Cursio listens to, the pinch that zooms a pane and the swipe that
//! puts the list of the tabs away. It is on unless the file says off, the template names it at its default among the keys at the top, and the reference says what it gates and what it leaves alone.

use super::*;

const REFERENCE: &str = include_str!("../../docs/REFERENCE.md");

#[test]
fn the_template_names_the_key_at_its_default_among_the_keys_at_the_top() {
    let line = "# trackpad_gestures = true";
    assert_eq!(TEMPLATE.lines().filter(|template| *template == line).count(), 1, "{line}");
    let at = |key: &str| TEMPLATE.lines().position(|line| line.starts_with(key)).expect(key);
    assert!(at("# sidebar_swipe") < at(line), "it follows the swipe that it gates");
    assert!(at(line) < at("# [terminal]"), "and it is a key of the top, not of a table");
}

#[test]
fn the_reference_says_what_the_switch_gates_and_what_it_leaves_alone() {
    let row = REFERENCE.lines().find(|line| line.starts_with("| `trackpad_gestures` |")).expect("the table has a row for trackpad_gestures");
    for word in ["`true`", "pinch", "swipe", "`sidebar_swipe`"] {
        assert!(row.contains(word), "the row does not say {word}: {row}");
    }
}

#[test]
fn the_gestures_are_on_unless_the_file_says_off() {
    assert!(Config::default().trackpad_gestures);
    assert!(Config::parse("").expect("an empty file").trackpad_gestures);
    assert!(Config::parse("trackpad_gestures = true\n").expect("a file of the test").trackpad_gestures);
    assert!(!Config::parse("trackpad_gestures = false\n").expect("a file of the test").trackpad_gestures);
}

#[test]
fn the_switch_writes_the_key_both_ways_and_leaves_the_rest_of_the_file_alone() {
    use crate::config_edit::{Pick, apply};
    let off = apply("font_size = 15\n", &Pick::TrackpadGestures(false).changes()).expect("a file of the test");
    assert!(off.contains("trackpad_gestures = false") && off.contains("font_size = 15"), "{off}");
    let on = apply(&off, &Pick::TrackpadGestures(true).changes()).expect("a file of the test");
    assert!(on.contains("trackpad_gestures = true") && !on.contains("trackpad_gestures = false") && on.contains("font_size = 15"), "{on}");
}
