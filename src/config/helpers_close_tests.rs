//! `[orchestration] helpers_close`: how long the tab of a helper that has finished stays before the window closes it. Never until the file says a time (what the window has always done),
//! and the three times, five minutes, half an hour and an hour; a word that is not one is a mistake of the file, told with its line and read as never, and the keys beside it are kept; the
//! template names the key at its default among the keys of its table; what the Settings' pick writes; and the reference says what the word is about. What the window does with it is
//! `workspace/helper_close.rs`; the row is `settings_ui/window_tests/helpers_close_row.rs`.

use super::*;
use crate::config_edit::{Pick, apply};
use std::time::Duration;

const REFERENCE: &str = include_str!("../../docs/REFERENCE.md");

const WORDS: [(&str, HelpersClose, Option<u64>); 4] = [
    ("never", HelpersClose::Never, None),
    ("5m", HelpersClose::After5, Some(5 * 60)),
    ("30m", HelpersClose::After30, Some(30 * 60)),
    ("1h", HelpersClose::After60, Some(60 * 60)),
];

#[test]
fn it_is_never_unless_the_file_says_a_time_and_each_word_reads_back_with_its_seconds() {
    assert_eq!(OrchestrationConfig::default().helpers_close, HelpersClose::Never);
    assert_eq!(Config::default().orchestration.helpers_close, HelpersClose::Never);
    assert_eq!(Config::parse("").unwrap().orchestration.helpers_close, HelpersClose::Never, "a file with no word for it");
    let table = Config::parse("[orchestration]\nmax_children = 3\n").unwrap().orchestration;
    assert_eq!((table.max_children, table.helpers_close), (3, HelpersClose::Never), "a table that has the other keys but not this one");
    for (word, close, seconds) in WORDS {
        let read = Config::parse(&format!("[orchestration]\nmax_children = 3\nhelpers_close = \"{word}\"\n")).unwrap().orchestration;
        assert_eq!(read.helpers_close, close, "{word}");
        assert_eq!(read.helpers_close.word(), word, "the word that is written is the word that was read");
        assert_eq!(read.helpers_close.after(), seconds.map(Duration::from_secs), "{word}");
        assert_eq!((read.enabled, read.max_depth, read.max_children, read.helpers_open), (true, 1, 3, HelpersOpen::Tab), "the keys beside it are read as they were");
    }
}

#[test]
fn a_word_that_is_not_one_of_the_four_is_told_with_its_line_and_read_as_never() {
    for word in ["Never", "5", "5min", "10m", "2h", "60m", "off", "", "always", "1 h"] {
        assert!(Config::parse(&format!("[orchestration]\nhelpers_close = \"{word}\"\n")).is_err(), "{word:?}");
    }
    assert!(Config::parse("[orchestration]\nhelpers_close = 5\n").is_err(), "a number is not a word of it");
    assert!(Config::parse("[orchestration]\nhelpers_close = true\n").is_err(), "a yes or a no is not a word of it");
    let text = "[orchestration]\nmax_depth = 2\nhelpers_close = \"soon\"\nmax_children = 3\n";
    let (config, left_out) = Config::parse_keeping_the_good_keys(text).unwrap();
    let orchestration = config.orchestration;
    assert_eq!((orchestration.max_depth, orchestration.max_children, orchestration.helpers_close), (2, 3, HelpersClose::Never), "the keys on both sides of it are kept");
    assert_eq!(left_out.len(), 1, "{left_out:?}");
    assert_eq!(left_out[0].line, 3, "the line of the key that is left out: {left_out:?}");
    assert!(left_out[0].key.contains("helpers_close"), "{left_out:?}");
}

#[test]
fn the_template_names_the_key_at_its_default_inside_the_table_of_the_limits_after_where_helpers_open() {
    let line = "# helpers_close = \"never\"";
    assert_eq!(TEMPLATE.lines().filter(|template| *template == line).count(), 1, "{line}");
    let at = |key: &str| TEMPLATE.lines().position(|line| line == key).unwrap_or_else(|| panic!("the template has no line {key:?}"));
    assert!(at("# [orchestration]") < at(line), "it is a key of the table");
    assert!(at("# helpers_open = \"tab\"") < at(line), "it follows where a helper opens, which it is the end of");
    // The lines of the table, uncommented, are a table that is read as the defaults say.
    let first = at("# [orchestration]");
    let table: String = TEMPLATE.lines().skip(first).take_while(|line| line.starts_with("# ")).map(|line| format!("{}\n", &line[2..])).collect();
    assert!(table.contains("helpers_close = \"never\""), "{table}");
    assert_eq!(Config::parse(&table).unwrap().orchestration, OrchestrationConfig::default(), "{table}");
    assert!(!TEMPLATE.lines().any(|line| line.starts_with("helpers_close")), "nothing is written until a word is picked");
}

#[test]
fn the_pick_of_the_settings_writes_the_key_once_in_the_table_and_it_is_read_back() {
    let sample = "[orchestration]\nmax_children = 4\n";
    for start in [TEMPLATE, sample, ""] {
        for (_, close, _) in WORDS {
            let text = apply(start, &Pick::HelpersClose(close).changes()).unwrap();
            assert_eq!(Config::parse(&text).unwrap().orchestration.helpers_close, close, "{text}");
            assert_eq!(text.lines().filter(|line| line.starts_with("helpers_close = ")).count(), 1, "{text}");
            // Another pick changes the one line and adds none, and a key beside it is not touched.
            let again = apply(&text, &Pick::HelpersClose(HelpersClose::After30).changes()).unwrap();
            assert_eq!(Config::parse(&again).unwrap().orchestration.helpers_close, HelpersClose::After30, "{again}");
            assert_eq!(again.lines().filter(|line| line.starts_with("helpers_close = ")).count(), 1, "{again}");
        }
    }
    let kept = apply(sample, &Pick::HelpersClose(HelpersClose::After5).changes()).unwrap();
    assert_eq!(Config::parse(&kept).unwrap().orchestration.max_children, 4, "{kept}");
}

#[test]
fn the_reference_says_what_each_word_does_and_what_is_never_closed() {
    let row = REFERENCE.lines().find(|line| line.starts_with("| `[orchestration]` |")).expect("the table has a row for the limits");
    for word in ["`helpers_close`", "`\"never\"` (the default)", "`\"5m\"`", "`\"30m\"`", "`\"1h\"`", "pinned", "in front", "unsent"] {
        assert!(row.contains(word), "the row of [orchestration] in REFERENCE.md does not say {word}");
    }
}
