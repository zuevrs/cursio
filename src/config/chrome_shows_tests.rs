//! `chrome`: what the window's top row (the traffic lights, the window's buttons and the strip of tabs) does in every layout. Three words and no others (a word that is not one is a mistake of the
//! file with its line, and the rest of the file is kept); one key when the setting writes it; the older key `chrome_when_list_away` is still read when this one is missing; what a window does until
//! the file says a word (`hover` in a person's own window and `always` in a window that a script drives and a unit test, as it always was); the template names it at that word; and the reference says
//! what each word does.

use super::*;
use crate::config_edit::{Pick, apply};

const REFERENCE: &str = include_str!("../../docs/REFERENCE.md");

#[test]
fn the_file_says_one_of_three_words_and_each_reads_back() {
    for (word, way) in [("always", ChromeShows::Always), ("hover", ChromeShows::Hover), ("hidden", ChromeShows::Hidden)] {
        let config = Config::parse(&format!("chrome = \"{word}\"\n")).unwrap();
        assert_eq!(config.chrome, Some(way), "{word}");
        assert_eq!(config.chrome_shows(), way, "a word that is said is the way, in a unit test too");
        assert_eq!(way.word(), word, "the word that is written is the word that was read");
    }
    assert_eq!(ChromeShows::default(), ChromeShows::Always, "what the enum is by itself is the old way");
}

#[test]
fn a_word_that_is_not_one_of_the_three_is_a_mistake_of_the_file_and_the_rest_is_kept() {
    for word in ["Hover", "ALWAYS", "never", "", "on", "auto", "click", "1"] {
        assert!(Config::parse(&format!("chrome = \"{word}\"")).is_err(), "{word:?}");
    }
    assert!(Config::parse("chrome = true").is_err(), "a yes or a no is not a word of it");
    let text = "tabs = \"vertical\"\nchrome = \"sometimes\"\ndensity = \"compact\"\n";
    let (config, left_out) = Config::parse_keeping_the_good_keys(text).unwrap();
    assert_eq!((config.tabs, config.density, config.chrome), (TabsLayout::Vertical, Density::Compact, None));
    assert_eq!(left_out.len(), 1, "{left_out:?}");
    assert_eq!(left_out[0].line, 2, "the line of the key that is left out: {left_out:?}");
    assert!(left_out[0].key.contains("chrome"), "{left_out:?}");
}

#[test]
fn the_older_key_is_read_when_the_new_one_is_missing_and_the_new_one_wins_when_both_are_there() {
    for (old, way) in [("always", ChromeShows::Always), ("hover", ChromeShows::Hover)] {
        let config = Config::parse(&format!("chrome_when_list_away = \"{old}\"\n")).unwrap();
        assert_eq!(config.chrome, None, "the file has no `chrome`");
        assert_eq!(config.chrome_shows(), way, "a person who set the older key keeps his word: {old}");
    }
    for old in ["always", "hover"] {
        let config = Config::parse(&format!("chrome_when_list_away = \"{old}\"\nchrome = \"hidden\"\n")).unwrap();
        assert_eq!(config.chrome_shows(), ChromeShows::Hidden, "the new key is the one that counts when both are there: {old}");
    }
    // The older key is still a word of the file and only a word: the old enum maps one to one.
    assert_eq!((ChromeShows::of_old(ChromeWhenListAway::Always), ChromeShows::of_old(ChromeWhenListAway::Hover)), (ChromeShows::Always, ChromeShows::Hover));
}

#[test]
fn a_file_that_says_nothing_leaves_a_window_that_a_script_drives_and_a_unit_test_the_old_way() {
    assert_eq!(Config::default().chrome, None, "nothing is written until a person chooses");
    assert_eq!(Config::parse("").unwrap().chrome, None);
    {
        let _script = OwnWindow::scripted();
        assert_eq!(Config::default().chrome_shows(), ChromeShows::Always, "a window that a script drives keeps the row as it always was");
    }
    {
        let _own = OwnWindow::now();
        assert_eq!(Config::default().chrome_shows(), ChromeShows::UNTIL_SAID, "a person's own window brings the row under the pointer");
        assert_eq!(ChromeShows::UNTIL_SAID, ChromeShows::Hover);
        assert_eq!(Config::parse("chrome = \"always\"\n").unwrap().chrome_shows(), ChromeShows::Always, "a file that says always keeps it in a person's own window too");
    }
}

#[test]
fn what_a_persons_own_window_does_until_the_file_says_is_the_one_line_that_the_template_names() {
    let line = format!("# chrome = \"{}\"", ChromeShows::UNTIL_SAID.word());
    assert_eq!(TEMPLATE.lines().filter(|template| *template == line).count(), 1, "the template does not say `{line}`");
    assert_eq!(Config::parse(&line[2..]).unwrap().chrome, Some(ChromeShows::UNTIL_SAID), "and what it says reads back");
    assert!(TEMPLATE.lines().filter(|template| template.starts_with("# chrome =")).count() == 1, "one line for the key, not two");
}

/// How many lines of the file are the key itself (a line of the template that is commented out is not, and the older key is another key).
fn keys(text: &str) -> usize {
    text.lines().filter(|line| line.trim_start().starts_with("chrome =")).count()
}

#[test]
fn the_setting_writes_one_key_and_nothing_else_moves() {
    for start in [TEMPLATE, "theme = \"dark\"\ntabs = \"vertical\"\n\n[terminal]\nscrollback = 5000\n"] {
        let before = Config::parse(start).unwrap();
        let text = apply(start, &Pick::Chrome(ChromeShows::Hidden).changes()).unwrap();
        let config = Config::parse(&text).unwrap();
        assert_eq!(config.chrome, Some(ChromeShows::Hidden));
        assert_eq!(config.tabs, before.tabs, "the layout of the tabs is not what it writes");
        assert_eq!(config.tabs_hide, before.tabs_hide, "nor the drawer");
        assert_eq!(config.bar_buttons_hidden, before.bar_buttons_hidden, "nor the buttons a person hid");
        assert_eq!(config.terminal.scrollback, before.terminal.scrollback, "so is the rest of the file");
        assert_eq!(keys(&text), 1, "one key is written, never two:\n{text}");
        assert!(text.contains("chrome = \"hidden\""), "the word of the file for it is hidden:\n{text}");
        let back = apply(&text, &Pick::Chrome(ChromeShows::Always).changes()).unwrap();
        assert_eq!(Config::parse(&back).unwrap().chrome, Some(ChromeShows::Always));
        assert_eq!(keys(&back), 1, "the same key is changed in place, and always is written as a word too (it is a person's word, not what is left when nothing is said)");
    }
}

#[test]
fn the_three_words_say_what_is_away_at_rest_and_what_brings_it() {
    assert_eq!([ChromeShows::Always, ChromeShows::Hover, ChromeShows::Hidden].map(ChromeShows::conceals), [false, true, true], "`always` draws the row; the other two take it away");
    assert_eq!([ChromeShows::Always, ChromeShows::Hover, ChromeShows::Hidden].map(ChromeShows::pointer_brings), [false, true, false], "only `hover` has the pointer bring it");
    assert_eq!(
        [ChromeShows::Always, ChromeShows::Hover, ChromeShows::Hidden].map(ChromeShows::strip_word),
        [TabsHide::Never, TabsHide::Auto, TabsHide::Hidden],
        "the strip of tabs is part of the row and goes the way the row goes"
    );
}

#[test]
fn the_row_of_the_tabs_that_hide_is_the_stronger_of_the_two_words() {
    use TabsHide::{Auto, Hidden, Never};
    for (tabs, row, expected) in [
        (Never, ChromeShows::Always, Never),
        (Never, ChromeShows::Hover, Auto),
        (Never, ChromeShows::Hidden, Hidden),
        (Auto, ChromeShows::Always, Auto),
        (Auto, ChromeShows::Hover, Auto),
        (Auto, ChromeShows::Hidden, Hidden),
        (Hidden, ChromeShows::Always, Hidden),
        (Hidden, ChromeShows::Hover, Hidden),
        (Hidden, ChromeShows::Hidden, Hidden),
    ] {
        assert_eq!(tabs.with_row(row), expected, "tabs_hide {tabs:?} with the row {row:?}");
    }
}

#[test]
fn the_reference_says_what_the_three_words_do() {
    let row = REFERENCE.lines().find(|line| line.starts_with("| `chrome` |")).expect("the table has a row for chrome");
    for word in [
        "`always`, `hover` or `hidden`",
        "traffic lights",
        "in every layout",
        "takes no room",
        "over the panes",
        "moving nothing",
        "Reveal toolbar",
        "12 points",
        "120 ms",
        "700 points",
        "`chrome_when_list_away`",
        "Settings, Appearance",
    ] {
        assert!(row.contains(word), "the row of chrome in REFERENCE.md does not say {word}");
    }
    // Its default column is the word a person's own window has until the file says one.
    assert!(row.starts_with(&format!("| `chrome` | `\"{}\"` |", ChromeShows::UNTIL_SAID.word())), "{}", &row[..60]);
}
