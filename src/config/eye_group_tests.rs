//! `eye_group` (build129 t4, b677): how the list of what goes on (the eye of the vertical tabs) is put in order. `session` unless the file says
//! `needs_you`; the two words and no others (a word that is not one is a mistake of the file with its line, and the rest of the file is kept, as
//! fix150 reads it); one key at the top of the file when the menu of the eye writes it; the template names it at its default; the reference says
//! what it does and what it does not do.

use super::*;
use crate::config_edit::{Pick, apply};

const REFERENCE: &str = include_str!("../../docs/REFERENCE.md");

#[test]
fn it_is_session_unless_the_file_says_needs_you_and_each_word_reads_back() {
    // Mended to the new fact (his b4160): `session` is what a window that a script drives and a unit test give; a person's own window has `needs_you` until the file says (`activity_default_tests`).
    let _script = OwnWindow::scripted();
    assert_eq!(Config::default().eye_group, EyeGroup::Session);
    assert_eq!(Config::parse("").unwrap().eye_group, EyeGroup::Session);
    for (word, group) in [("session", EyeGroup::Session), ("needs_you", EyeGroup::NeedsYou)] {
        let read = Config::parse(&format!("eye_group = \"{word}\"\n")).unwrap().eye_group;
        assert_eq!(read, group, "{word}");
        assert_eq!(read.word(), word, "the word that is written is the word that was read");
    }
    assert_eq!(Config::parse("tabs = \"vertical\"\n").unwrap().eye_group, EyeGroup::Session, "the layout of the tabs does not order the eye's list");
    assert_eq!(Config::parse("activity_idle = true\n").unwrap().eye_group, EyeGroup::Session, "nor does what the list keeps");
}

#[test]
fn a_word_that_is_not_one_of_the_two_is_a_mistake_of_the_file_and_the_rest_is_kept() {
    // The key that is left out has the word of the window that is held: the old one here (`activity_default_tests` holds a person's own window).
    let _script = OwnWindow::scripted();
    for word in ["needs you", "NeedsYou", "needs-you", "Session", "priority", "", "yes", "1", "state", "needs"] {
        assert!(Config::parse(&format!("eye_group = \"{word}\"")).is_err(), "{word:?}");
    }
    assert!(Config::parse("eye_group = true").is_err(), "a yes or a no is not a word of it");
    assert!(Config::parse("eye_group = 2").is_err());
    let text = "tabs = \"vertical\"\neye_group = \"priority\"\ndensity = \"compact\"\n";
    let (config, left_out) = Config::parse_keeping_the_good_keys(text).unwrap();
    assert_eq!((config.tabs, config.density, config.eye_group), (TabsLayout::Vertical, Density::Compact, EyeGroup::Session));
    assert_eq!(left_out.len(), 1, "{left_out:?}");
    assert_eq!(left_out[0].line, 2, "the line of the key that is left out: {left_out:?}");
    assert!(left_out[0].key.contains("eye_group"), "{left_out:?}");
}

/// How many lines of the file are the key itself (a line of the template that is commented out is not).
fn keys(text: &str) -> usize {
    text.lines().filter(|line| line.trim_start().starts_with("eye_group")).count()
}

#[test]
fn the_menu_of_the_eye_writes_one_key_at_the_top_and_nothing_else_moves() {
    for start in [TEMPLATE, "theme = \"dark\"\ntabs = \"vertical\"\n\n[terminal]\nscrollback = 5000\n"] {
        let before = Config::parse(start).unwrap();
        let text = apply(start, &Pick::EyeGroup(EyeGroup::NeedsYou).changes()).unwrap();
        let config = Config::parse(&text).unwrap();
        assert_eq!(config.eye_group, EyeGroup::NeedsYou);
        assert_eq!(config.tabs, before.tabs, "the layout of the tabs is not what the ordering writes");
        assert_eq!(config.tabs_hide, before.tabs_hide, "nor is whether the list hides");
        assert_eq!(config.activity_idle, before.activity_idle, "nor what the eye keeps");
        assert_eq!(config.terminal.scrollback, before.terminal.scrollback, "so is the rest of the file");
        assert_eq!(keys(&text), 1, "one key is written, never two:\n{text}");
        assert!(text.contains("eye_group = \"needs_you\""), "the word of the file for it is needs_you:\n{text}");
        let back = apply(&text, &Pick::EyeGroup(EyeGroup::Session).changes()).unwrap();
        assert_eq!(Config::parse(&back).unwrap().eye_group, EyeGroup::Session);
        assert_eq!(keys(&back), 1, "the same key is changed in place");
    }
}

#[test]
fn the_template_names_the_key_at_its_default_among_the_keys_at_the_top() {
    // Mended to the new fact (his b4160): the template names the word that a person's own window has until the file says, which is now `needs_you`.
    let line = "# eye_group = \"needs_you\"";
    assert_eq!(TEMPLATE.lines().filter(|template| *template == line).count(), 1, "{line}");
    assert_eq!(Config::parse(&line[2..]).unwrap().eye_group, EyeGroup::NeedsYou);
    assert_eq!(Config::parse("eye_group = \"session\"").unwrap().eye_group, EyeGroup::Session, "and the other word is read");
    let at = |key: &str| TEMPLATE.lines().position(|line| line.starts_with(key)).unwrap();
    assert!(at("# tabs_hide") < at("# eye_group"), "it follows the keys of the tabs that stand at the top");
    assert!(at("# eye_group") < at("# [terminal]"), "and it is a key of the top, not of a table");
}

#[test]
fn the_reference_says_what_the_ordering_does_and_does_not_do() {
    let row = REFERENCE.lines().find(|line| line.starts_with("| `eye_group` |")).expect("the table has a row for eye_group");
    // Mended to the new fact by design36 (his A762, rule 8): the button that the row names is a funnel at the foot of the vertical tabs, not an eye at the top of them, and it is
    // "not lit" and no longer "off".
    for word in [
        "`session` or `needs_you`",
        "the funnel at the foot of the vertical tabs",
        "what asks, what failed",
        "stay in the order of the tabs",
        "with the funnel not lit every tab is listed",
        "`Group by`",
        "`Needs you first`",
        "right press on the funnel",
    ] {
        assert!(row.contains(word), "the row of eye_group in REFERENCE.md does not say {word}");
    }
    // Mended to the new fact (his b4160): the default that the row writes is the word of a person's own window.
    assert!(row.contains("| `\"needs_you\"` |"), "the default is written in the row");
}
