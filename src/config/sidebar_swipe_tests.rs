//! `sidebar_swipe` (build118 t4): off unless the file says a word, the three words and no others (a word that is not one is a mistake of the file with its
//! line, and the rest of the file is kept), the template names it at its default, and the reference says what it does, what it does not do and that Settings has
//! no row for it. Since his A980b nothing in the window writes the key (the row `Tab list` writes `tabs_hide`, and a list that is hidden at the edge is swiped
//! whatever this says: `workspace::sidebar_swipe_tests`), so the key is only read.

use super::*;

const REFERENCE: &str = include_str!("../../docs/REFERENCE.md");

#[test]
fn it_is_off_unless_the_file_says_a_word_and_each_word_reads_back() {
    assert_eq!(Config::default().sidebar_swipe, SidebarSwipe::Off);
    assert_eq!(Config::parse("").unwrap().sidebar_swipe, SidebarSwipe::Off);
    for (word, mode) in [("off", SidebarSwipe::Off), ("option", SidebarSwipe::WithOption), ("always", SidebarSwipe::Always)] {
        let read = Config::parse(&format!("sidebar_swipe = \"{word}\"\n")).unwrap().sidebar_swipe;
        assert_eq!(read, mode, "{word}");
        // MENDED to the new fact (his A980b): `SidebarSwipe::word` and its pin (the word that is written is the word that was read) went with the one writer of the key, `Pick::SidebarSwipe`; the file is only read.
    }
    assert_eq!(Config::parse("tabs = \"vertical\"\n").unwrap().sidebar_swipe, SidebarSwipe::Off, "the layout of the tabs does not turn it on");
}

#[test]
fn a_word_that_is_not_one_of_the_three_is_a_mistake_of_the_file_and_the_rest_is_kept() {
    for word in ["on", "Option", "ALWAYS", "alt", "", "yes", "1", "swipe"] {
        assert!(Config::parse(&format!("sidebar_swipe = \"{word}\"")).is_err(), "{word:?}");
    }
    assert!(Config::parse("sidebar_swipe = true").is_err(), "a yes or a no is not a word of it");
    assert!(Config::parse("sidebar_swipe = 2").is_err());
    let text = "tabs = \"vertical\"\nsidebar_swipe = \"sometimes\"\ndensity = \"compact\"\n";
    let (config, left_out) = Config::parse_keeping_the_good_keys(text).unwrap();
    assert_eq!((config.tabs, config.density, config.sidebar_swipe), (TabsLayout::Vertical, Density::Compact, SidebarSwipe::Off));
    assert_eq!(left_out.len(), 1, "{left_out:?}");
    assert_eq!(left_out[0].line, 2, "the line of the key that is left out: {left_out:?}");
    assert!(left_out[0].key.contains("sidebar_swipe"), "{left_out:?}");
}

// MENDED to the new fact (his A980b): `the_setting_writes_one_key_at_the_top_and_nothing_else_moves` is gone with `Pick::SidebarSwipe`: the page has no row for this key any more (the one row `Tab list` writes
// `tabs_hide`, pinned in `tabs_hide_tests` and `settings_ui::window_tests::tab_list_row`), so no pick writes it. What stays pinned is what the file may say: the three words, the mistakes, the template and the manual.

#[test]
fn the_template_names_the_key_at_its_default_among_the_keys_at_the_top() {
    let line = "# sidebar_swipe = \"off\"";
    assert_eq!(TEMPLATE.lines().filter(|template| *template == line).count(), 1, "{line}");
    assert_eq!(Config::parse(&line[2..]).unwrap().sidebar_swipe, SidebarSwipe::Off);
    let at = |key: &str| TEMPLATE.lines().position(|line| line.starts_with(key)).unwrap();
    assert!(at("# pane_style") < at("# sidebar_swipe"), "it follows the keys of the look that stand at the top");
    assert!(at("# sidebar_swipe") < at("# [terminal]"), "and it is a key of the top, not of a table");
}

#[test]
fn the_reference_says_what_the_gesture_does_and_does_not_do() {
    let row = REFERENCE.lines().find(|line| line.starts_with("| `sidebar_swipe` |")).expect("the table has a row for sidebar_swipe");
    for word in [
        "`off`, `option` or `always`",
        "two fingers",
        "trackpad",
        "⌥",
        "a program that has the mouse",
        "under 480 points",
        "`tabs` is not changed",
        "the width it was dragged to is kept",
        // MENDED to the new fact (his A980b): the page has no row `Sidebar swipe` any more; the manual says in one sentence that the row `Tab list` writes `tabs_hide` and that the swipe is on whatever this key says
        // while that is `auto`.
        "`Tab list`",
        "whatever this key says",
    ] {
        assert!(row.contains(word), "the row of sidebar_swipe in REFERENCE.md does not say {word}");
    }
}
