//! `pane_head` (Rex Beta's pane header behaviour: always, on hover, never): `hover` unless the file says otherwise, the three words and no others (a word that is not one
//! is a mistake of the file with its line, and the rest of the file is kept), one key at the top of the file when the setting writes it, and the template and the
//! reference say it.

use super::*;
use crate::config_edit::{Pick, apply};

const REFERENCE: &str = include_str!("../../docs/REFERENCE.md");

#[test]
fn it_is_hover_unless_the_file_says_always_or_hidden_and_each_word_reads_back() {
    assert_eq!(Config::default().pane_head, PaneHeadShows::Hover);
    assert_eq!(Config::parse("").unwrap().pane_head, PaneHeadShows::Hover);
    for (word, mode) in [("always", PaneHeadShows::Always), ("hover", PaneHeadShows::Hover), ("hidden", PaneHeadShows::Hidden)] {
        let read = Config::parse(&format!("pane_head = \"{word}\"\n")).unwrap().pane_head;
        assert_eq!(read, mode, "{word}");
        assert_eq!(read.word(), word, "the word that is written is the word that was read");
    }
    assert_eq!(Config::parse("pane_style = \"compact\"\n").unwrap().pane_head, PaneHeadShows::Hover, "how tall the head is does not say whether it is drawn");
    assert_eq!(Config::parse("pane_buttons_hidden = [\"pane-zoom\"]\n").unwrap().pane_head, PaneHeadShows::Hover, "nor do the buttons that a head leaves out");
}

#[test]
fn a_word_that_is_not_one_of_the_three_is_a_mistake_of_the_file_and_the_rest_is_kept() {
    for word in ["on", "Always", "HIDDEN", "never", "on_hover", "onhover", "", "yes", "1", "sometimes"] {
        assert!(Config::parse(&format!("pane_head = \"{word}\"")).is_err(), "{word:?}");
    }
    assert!(Config::parse("pane_head = true").is_err(), "a yes or a no is not a word of it");
    assert!(Config::parse("pane_head = 2").is_err());
    let text = "pane_style = \"compact\"\npane_head = \"sometimes\"\ndensity = \"compact\"\n";
    let (config, left_out) = Config::parse_keeping_the_good_keys(text).unwrap();
    assert_eq!((config.pane_style, config.density, config.pane_head), (PaneStyle::Compact, Density::Compact, PaneHeadShows::Hover));
    assert_eq!(left_out.len(), 1, "{left_out:?}");
    assert_eq!(left_out[0].line, 2, "the line of the key that is left out: {left_out:?}");
    assert!(left_out[0].key.contains("pane_head"), "{left_out:?}");
}

/// How many lines of the file are the key itself (a line of the template that is commented out is not).
fn keys(text: &str) -> usize {
    text.lines().filter(|line| line.trim_start().starts_with("pane_head")).count()
}

#[test]
fn the_setting_writes_one_key_at_the_top_and_nothing_else_moves() {
    for start in [TEMPLATE, "theme = \"dark\"\npane_style = \"compact\"\n\n[terminal]\nscrollback = 5000\n"] {
        let before = Config::parse(start).unwrap();
        let text = apply(start, &Pick::PaneHead(PaneHeadShows::Hidden).changes()).unwrap();
        let config = Config::parse(&text).unwrap();
        assert_eq!(config.pane_head, PaneHeadShows::Hidden);
        assert_eq!(config.pane_style, before.pane_style, "how tall the head is stays as it was");
        assert_eq!(config.pane_buttons_hidden, before.pane_buttons_hidden, "so do the buttons it leaves out");
        assert_eq!(config.terminal.scrollback, before.terminal.scrollback, "and the rest of the file");
        assert_eq!(keys(&text), 1, "one key is written, never two:\n{text}");
        assert!(text.contains("pane_head = \"hidden\""), "the word of the file for it is hidden:\n{text}");
        let back = apply(&text, &Pick::PaneHead(PaneHeadShows::Hover).changes()).unwrap();
        assert_eq!(Config::parse(&back).unwrap().pane_head, PaneHeadShows::Hover);
        assert_eq!(keys(&back), 1, "the same key is changed in place");
    }
}

#[test]
fn the_reference_and_the_template_say_the_key() {
    assert!(REFERENCE.contains("| `pane_head` |"), "docs/REFERENCE.md has a row for pane_head");
    assert!(TEMPLATE.contains("# pane_head = \"hover\""), "the template has the key, commented out, with today's word");
}
