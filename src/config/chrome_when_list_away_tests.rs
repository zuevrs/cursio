//! `chrome_when_list_away` (design40): whether the window's top buttons stay drawn while the list of the vertical tabs is put away (`always`) or come only under
//! the pointer (`hover`). The two words and no others (a word that is not one is a mistake of the file with its line, and the rest of the file is kept); one key when
//! the setting writes it; what a window does until the file says a word (`hover` in a person's own window by the owner's word of 2026-11-17 10:58, and `always` in a window that a script drives and a
//! unit test as it always was); the template names it at the word a window has; and the reference says what it does and what it does not do.

use super::*;
use crate::config_edit::{Pick, apply};

const REFERENCE: &str = include_str!("../../docs/REFERENCE.md");

#[test]
fn the_file_says_one_of_two_words_and_each_reads_back() {
    for (word, way) in [("always", ChromeWhenListAway::Always), ("hover", ChromeWhenListAway::Hover)] {
        let config = Config::parse(&format!("chrome_when_list_away = \"{word}\"\n")).unwrap();
        assert_eq!(config.chrome_when_list_away, Some(way), "{word}");
        assert_eq!(config.chrome_when_list_away(), way, "a word that is said is the way, in a unit test too");
        assert_eq!(way.word(), word, "the word that is written is the word that was read");
    }
    assert_eq!((ChromeWhenListAway::Always.other(), ChromeWhenListAway::Hover.other()), (ChromeWhenListAway::Hover, ChromeWhenListAway::Always), "the command goes to the other");
    assert_eq!(ChromeWhenListAway::default(), ChromeWhenListAway::Always, "what the enum is by itself is the old way");
}

#[test]
fn a_word_that_is_not_one_of_the_two_is_a_mistake_of_the_file_and_the_rest_is_kept() {
    for word in ["Hover", "ALWAYS", "never", "", "on", "both", "click", "1"] {
        assert!(Config::parse(&format!("chrome_when_list_away = \"{word}\"")).is_err(), "{word:?}");
    }
    assert!(Config::parse("chrome_when_list_away = true").is_err(), "a yes or a no is not a word of it");
    let text = "tabs = \"vertical\"\nchrome_when_list_away = \"sometimes\"\ndensity = \"compact\"\n";
    let (config, left_out) = Config::parse_keeping_the_good_keys(text).unwrap();
    assert_eq!((config.tabs, config.density, config.chrome_when_list_away), (TabsLayout::Vertical, Density::Compact, None));
    assert_eq!(left_out.len(), 1, "{left_out:?}");
    assert_eq!(left_out[0].line, 2, "the line of the key that is left out: {left_out:?}");
    assert!(left_out[0].key.contains("chrome_when_list_away"), "{left_out:?}");
}

#[test]
fn a_file_that_says_nothing_leaves_a_window_that_a_script_drives_and_a_unit_test_the_old_way() {
    assert_eq!(Config::default().chrome_when_list_away, None, "nothing is written until a person chooses");
    assert_eq!(Config::parse("").unwrap().chrome_when_list_away, None);
    // This test is a unit test: not a person's own window. The calm rule is the one of the set of buttons (`chrome_buttons::calm_window`), so every old script, picture and
    // test keeps the buttons it always clicked unless `CURSIO_CHROME=calm` asks, and then the window is what a person's own is.
    let calm = std::env::var_os("CURSIO_CHROME").is_some_and(|word| word == "calm");
    assert_eq!(crate::chrome_buttons::calm_window(), calm);
    let expected = if calm { ChromeWhenListAway::UNTIL_SAID } else { ChromeWhenListAway::Always };
    assert_eq!(Config::default().chrome_when_list_away(), expected);
}

// His word of 2026-11-17 10:58 (A960, «я не говорил всегда его показывать»): a person's own window does not draw the traffic lights and the two top buttons while the list of the vertical
// tabs is put away; they come under the pointer until he chooses `Always` in Settings or by the palette line. His line of 2026-11-16 12:55 (A932a, `chrome_when_list_away = "always"`) had
// been read as the other way and made `always` the default for a day. The line that sets it is `ChromeWhenListAway::UNTIL_SAID`; this pin is the other half, so that a change of that word
// is a deliberate edit of this line too and not a quiet one that the template and the reference follow.
#[test]
fn a_persons_own_window_hides_the_top_buttons_until_he_chooses_always() {
    assert_eq!(ChromeWhenListAway::UNTIL_SAID, ChromeWhenListAway::Hover, "the word of 2026-11-17 10:58: the buttons come under the pointer until `always` is chosen");
}

#[test]
fn what_a_persons_own_window_does_until_the_file_says_is_the_one_line_that_the_template_names() {
    // What a person's own window does until the file says a word is one constant, and the template's commented line says the same word, so that the line that flips it flips the document with it.
    let line = format!("# chrome_when_list_away = \"{}\"", ChromeWhenListAway::UNTIL_SAID.word());
    assert_eq!(TEMPLATE.lines().filter(|template| *template == line).count(), 1, "the template does not say `{line}`");
    assert_eq!(Config::parse(&line[2..]).unwrap().chrome_when_list_away, Some(ChromeWhenListAway::UNTIL_SAID), "and what it says reads back");
    assert!(TEMPLATE.lines().filter(|template| template.starts_with("# chrome_when_list_away")).count() == 1, "one line for the key, not two");
}

/// How many lines of the file are the key itself (a line of the template that is commented out is not).
fn keys(text: &str) -> usize {
    text.lines().filter(|line| line.trim_start().starts_with("chrome_when_list_away")).count()
}

#[test]
fn the_setting_writes_one_key_and_nothing_else_moves() {
    for start in [TEMPLATE, "theme = \"dark\"\ntabs = \"vertical\"\n\n[terminal]\nscrollback = 5000\n"] {
        let before = Config::parse(start).unwrap();
        let text = apply(start, &Pick::ChromeWhenListAway(ChromeWhenListAway::Hover).changes()).unwrap();
        let config = Config::parse(&text).unwrap();
        assert_eq!(config.chrome_when_list_away, Some(ChromeWhenListAway::Hover));
        assert_eq!(config.tabs, before.tabs, "the layout of the tabs is not what it writes");
        assert_eq!(config.tabs_hide, before.tabs_hide, "nor the drawer");
        assert_eq!(config.bar_buttons_hidden, before.bar_buttons_hidden, "nor the buttons a person hid");
        assert_eq!(config.terminal.scrollback, before.terminal.scrollback, "so is the rest of the file");
        assert_eq!(keys(&text), 1, "one key is written, never two:\n{text}");
        assert!(text.contains("chrome_when_list_away = \"hover\""), "the word of the file for it is hover:\n{text}");
        let back = apply(&text, &Pick::ChromeWhenListAway(ChromeWhenListAway::Always).changes()).unwrap();
        assert_eq!(Config::parse(&back).unwrap().chrome_when_list_away, Some(ChromeWhenListAway::Always));
        assert_eq!(keys(&back), 1, "the same key is changed in place, and always is written as a word too (it is a person's word, not what is left when nothing is said)");
    }
}

// Mended to the new fact (his A1044a-b, rule 8): the row said the pill goes "1.2 seconds" after the pointer has left; Rex's top buttons wait for nothing and come and go in 120 ms, kept
// by 12 points under the row, so the row says those numbers.
#[test]
fn the_reference_says_what_the_two_words_do_and_do_not_do() {
    let row = REFERENCE.lines().find(|line| line.starts_with("| `chrome_when_list_away` |")).expect("the table has a row for chrome_when_list_away");
    for word in [
        "`always` or `hover`",
        "the list of the vertical tabs is put away",
        // MENDED to the new fact (`pack_strip_rex_numbers_1121`, his A1044a, rule 8): the top row of a window with the list is the list's title row, 42 points high (it was 44), and the manual says so.
        "top row of the window (42 points high",
        "in 120 ms",
        "12 points under that row",
        "the moment the pointer is past those 12 points",
        "full screen",
        "700 points",
        // MENDED to the new fact (his A1163d, rule 8): Settings has no row of its own for the key, and the manual says where its old title went.
        "Settings has no row of its own for it",
        "the one row `Tab list`",
        "`Show the top buttons only on hover while the tab list is away`",
    ] {
        assert!(row.contains(word), "the row of chrome_when_list_away in REFERENCE.md does not say {word}");
    }
    // Its default column is the word a person's own window has until the file says one.
    assert!(row.starts_with(&format!("| `chrome_when_list_away` | `\"{}\"` |", ChromeWhenListAway::UNTIL_SAID.word())), "{}", &row[..60]);
}
