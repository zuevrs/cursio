//! `tabs_hide` (build124 t2): the list of the vertical tabs that hides until the pointer is at the left edge. `never` unless the file says `auto` or `hidden` (the third word, his A1046b: the
//! tabs hide and the pointer brings nothing); the three words and no others (a word that is not one is a mistake of the file with its line, and the rest of the file is kept, as fix150 reads it); one key at the
//! top of the file when the setting writes it; the template names it at its default; the reference says what it does and what it does not do.

use super::*;
use crate::config_edit::{Pick, apply};

const REFERENCE: &str = include_str!("../../docs/REFERENCE.md");

#[test]
fn it_is_never_unless_the_file_says_auto_or_hidden_and_each_word_reads_back() {
    assert_eq!(Config::default().tabs_hide, TabsHide::Never);
    assert_eq!(Config::parse("").unwrap().tabs_hide, TabsHide::Never);
    // Extended to the new fact (his A1046b, rule 8): `hidden` is a word of it, the third, appended after the two that were.
    for (word, mode) in [("never", TabsHide::Never), ("auto", TabsHide::Auto), ("hidden", TabsHide::Hidden)] {
        let read = Config::parse(&format!("tabs_hide = \"{word}\"\n")).unwrap().tabs_hide;
        assert_eq!(read, mode, "{word}");
        assert_eq!(read.word(), word, "the word that is written is the word that was read");
    }
    assert_eq!(Config::parse("tabs = \"vertical\"\n").unwrap().tabs_hide, TabsHide::Never, "the layout of the tabs does not hide the list");
    assert_eq!(Config::parse("sidebar_swipe = \"always\"\n").unwrap().tabs_hide, TabsHide::Never, "nor does the swipe, which is the hand's");
}

#[test]
fn a_word_that_is_not_one_of_the_three_is_a_mistake_of_the_file_and_the_rest_is_kept() {
    // Renamed from `..._one_of_the_two_...` (his A1046b, rule 8): the words that are mistakes are the same and two more are added, `Hidden` and `HIDDEN`: a word is written in lower case.
    for word in ["on", "Auto", "ALWAYS", "hide", "", "yes", "1", "hover", "off", "sometimes", "Hidden", "HIDDEN", "hiding", "none"] {
        assert!(Config::parse(&format!("tabs_hide = \"{word}\"")).is_err(), "{word:?}");
    }
    assert!(Config::parse("tabs_hide = true").is_err(), "a yes or a no is not a word of it");
    assert!(Config::parse("tabs_hide = 2").is_err());
    let text = "tabs = \"vertical\"\ntabs_hide = \"sometimes\"\ndensity = \"compact\"\n";
    let (config, left_out) = Config::parse_keeping_the_good_keys(text).unwrap();
    assert_eq!((config.tabs, config.density, config.tabs_hide), (TabsLayout::Vertical, Density::Compact, TabsHide::Never));
    assert_eq!(left_out.len(), 1, "{left_out:?}");
    assert_eq!(left_out[0].line, 2, "the line of the key that is left out: {left_out:?}");
    assert!(left_out[0].key.contains("tabs_hide"), "{left_out:?}");
}

/// How many lines of the file are the key itself (a line of the template that is commented out is not).
fn keys(text: &str) -> usize {
    text.lines().filter(|line| line.trim_start().starts_with("tabs_hide")).count()
}

#[test]
fn the_setting_writes_one_key_at_the_top_and_nothing_else_moves() {
    for start in [TEMPLATE, "theme = \"dark\"\ntabs = \"vertical\"\n\n[terminal]\nscrollback = 5000\n"] {
        let before = Config::parse(start).unwrap();
        let text = apply(start, &Pick::TabsHide(TabsHide::Auto).changes()).unwrap();
        let config = Config::parse(&text).unwrap();
        assert_eq!(config.tabs_hide, TabsHide::Auto);
        assert_eq!(config.tabs, before.tabs, "the layout of the tabs is not what the hiding writes");
        assert_eq!(config.sidebar_swipe, before.sidebar_swipe, "nor the swipe");
        assert_eq!(config.terminal.scrollback, before.terminal.scrollback, "so is the rest of the file");
        assert_eq!(keys(&text), 1, "one key is written, never two:\n{text}");
        assert!(text.contains("tabs_hide = \"auto\""), "the word of the file for it is auto:\n{text}");
        let back = apply(&text, &Pick::TabsHide(TabsHide::Never).changes()).unwrap();
        assert_eq!(Config::parse(&back).unwrap().tabs_hide, TabsHide::Never);
        assert_eq!(keys(&back), 1, "the same key is changed in place");
    }
}

#[test]
fn the_third_word_is_written_as_hidden_in_the_one_key_and_a_wrong_case_costs_the_key_and_not_the_file() {
    for start in [TEMPLATE, "theme = \"dark\"\ntabs = \"vertical\"\n\n[terminal]\nscrollback = 5000\n"] {
        let text = apply(start, &Pick::TabsHide(TabsHide::Hidden).changes()).unwrap();
        assert_eq!(Config::parse(&text).unwrap().tabs_hide, TabsHide::Hidden);
        assert_eq!(keys(&text), 1, "one key is written, never two:\n{text}");
        assert!(text.contains("tabs_hide = \"hidden\""), "the word of the file for it is hidden:\n{text}");
        let back = apply(&text, &Pick::TabsHide(TabsHide::Auto).changes()).unwrap();
        assert_eq!(Config::parse(&back).unwrap().tabs_hide, TabsHide::Auto, "and the same key goes to another word in place");
        assert_eq!(keys(&back), 1);
    }
    let (config, left_out) = Config::parse_keeping_the_good_keys("tabs = \"vertical\"\ntabs_hide = \"Hidden\"\n").unwrap();
    assert_eq!((config.tabs, config.tabs_hide), (TabsLayout::Vertical, TabsHide::Never), "a word that is not read is the default, and the good key stays");
    assert_eq!(left_out.len(), 1, "{left_out:?}");
}

#[test]
fn the_template_names_the_key_at_its_default_among_the_keys_at_the_top() {
    let line = "# tabs_hide = \"never\"";
    assert_eq!(TEMPLATE.lines().filter(|template| *template == line).count(), 1, "{line}");
    assert_eq!(Config::parse(&line[2..]).unwrap().tabs_hide, TabsHide::Never);
    assert_eq!(Config::parse("tabs_hide = \"auto\"").unwrap().tabs_hide, TabsHide::Auto, "and the other word is read");
    let at = |key: &str| TEMPLATE.lines().position(|line| line.starts_with(key)).unwrap();
    assert!(at("# pane_style") < at("# tabs_hide"), "it follows the keys of the look that stand at the top");
    assert!(at("# tabs_hide") < at("# [terminal]"), "and it is a key of the top, not of a table");
}

#[test]
fn the_reference_says_what_the_hiding_does_and_does_not_do() {
    let row = REFERENCE.lines().find(|line| line.starts_with("| `tabs_hide` |")).expect("the table has a row for tabs_hide");
    for word in [
        // MENDED to the new fact (his A1046b): the key has a third word, `hidden`, and the row names the three where it named two (`never` or `auto`).
        "`never`, `auto` or `hidden`",
        "left edge",
        "over the panes",
        "`tabs` is not changed",
        // MENDED to the new fact (his A1039f): the key was "nothing with the tabs along the top"; it is read with the strip of the horizontal tabs now (it comes back at the top edge, in the bar's row, or at the
        // bottom edge, over the panes), and the manual says so.
        "strip of the horizontal tabs",
        // MENDED to the new fact (`pack_strip_rex_numbers_1121`, his A1044a, rule 8): the strip is brought by the pointer anywhere in ITS ROW (the bar's row at the top of the window, or the 42 points at the bottom), no
        // longer by a "top edge" or a "bottom edge" of a few points; it stays within 12 points past the row, goes at once when the pointer is further, and comes and goes as a fade of 120 ms: the manual says those words.
        "its row at the top of the window",
        "in the 42 points at the bottom of the window",
        "within 12 points past it",
        "nothing waits",
        "a fade of 120 ms",
        "under 480 points",
        // MENDED to the new fact (his A980b): the row of Settings, Appearance is `Tab list` (it was `Auto-hide the tab list`, and before that `Hide the tab list`), with the choices `Always` and `On hover` since
        // his A1039f (they were `Always shown` and `Hidden at the edge`: one pair of words for the list and the strip), and the manual says the names that the page shows.
        "`Tab list`",
        // MENDED to the new fact (his A1046b): the choices are three now, `Always`, `On hover` and `Hidden` (the two were `Always` and `On hover`), and the row says how the tabs come back.
        "`Always`, `On hover` and `Hidden`",
        "`hidden`",
        "`Reveal the tabs`",
        "never locked out",
    ] {
        assert!(row.contains(word), "the row of tabs_hide in REFERENCE.md does not say {word}");
    }
}
