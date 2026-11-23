//! The key `sidebar_text_size`: how big the text of the sidebar's rows is, in points. No key until the file says a number (the system's size then); a number is kept as the file has it and
//! is taken to the ends 11 and 15 where it is used; a value that is no whole number costs the key and not the file; the line of the template where a person finds it, the row of
//! `docs/REFERENCE.md` that tells it, and what the settings write for it. What the size does to a row is in `sidebar_text` and `workspace::sidebar::text_tests`, and the row that sets it is in
//! `settings_ui`.
use super::*;
use crate::config_edit::{Change, Pick, apply};

const REFERENCE: &str = include_str!("../../docs/REFERENCE.md");

/// The template's own line for the key with its `# ` taken off, as a person uncomments it: it must be one line and parse.
fn template_line(key: &str) -> String {
    let lines: Vec<String> =
        TEMPLATE.lines().filter(|line| line.starts_with(&format!("# {key} = "))).map(|line| format!("{}\n", &line[2..])).collect();
    assert_eq!(lines.len(), 1, "the template has one line for {key}");
    lines.concat()
}

#[test]
fn there_is_no_size_until_the_file_says_one() {
    assert_eq!(Config::parse("").unwrap().sidebar_text_size, None);
    assert_eq!(Config::default().sidebar_text_size, None);
    assert_eq!(Config::parse(TEMPLATE).unwrap().sidebar_text_size, None, "the template says the key only in a comment");
}

#[test]
fn a_number_is_read_and_a_word_is_a_mistake_of_the_file() {
    assert_eq!(Config::parse("sidebar_text_size = 14").unwrap().sidebar_text_size, Some(14));
    assert_eq!(Config::parse("sidebar_text_size = 11\nui_scale = 125").unwrap().sidebar_text_size, Some(11), "beside the other keys");
    assert!(Config::parse("sidebar_text_size = \"big\"").is_err(), "a word is a mistake of the file");
    assert!(Config::parse("sidebar_text_size = 13.5").is_err(), "so is a number with a fraction: the size is whole points");
    assert!(Config::parse("sidebar_text_size = -3").is_err(), "and one under nought");
}

#[test]
fn a_number_outside_the_range_is_kept_and_used_as_the_nearest_end() {
    assert_eq!(Config::parse("sidebar_text_size = 90").unwrap().sidebar_text_size, Some(90), "what the file says is what the config keeps");
    assert_eq!(SIDEBAR_TEXT_LEAST, 11);
    assert_eq!(SIDEBAR_TEXT_MOST, 15);
}

#[test]
fn the_template_has_one_line_for_it_and_that_line_parses() {
    let line = template_line("sidebar_text_size");
    assert_eq!(Config::parse(&line).unwrap().sidebar_text_size, Some(13), "{line}");
}

#[test]
fn what_the_settings_write_is_the_key_with_a_number_and_none_takes_the_key_out() {
    for start in [TEMPLATE, "ui_scale = 110\n", ""] {
        let set = apply(start, &Pick::SidebarTextSize(Some(14)).changes()).unwrap();
        let config = Config::parse(&set).unwrap();
        assert_eq!(config.sidebar_text_size, Some(14), "{set}");
        assert!(set.lines().take_while(|line| !line.starts_with('[')).any(|line| line.starts_with("sidebar_text_size = 14")), "at the top of the file: {set}");
        // Another size is the same line and not a new one.
        let again = apply(&set, &Pick::SidebarTextSize(Some(12)).changes()).unwrap();
        assert_eq!(Config::parse(&again).unwrap().sidebar_text_size, Some(12), "{again}");
        assert_eq!(again.lines().filter(|line| line.starts_with("sidebar_text_size")).count(), 1, "{again}");
        // The system's size is no line at all.
        let back = apply(&again, &Pick::SidebarTextSize(None).changes()).unwrap();
        assert_eq!(Config::parse(&back).unwrap().sidebar_text_size, None, "{back}");
        assert!(!back.lines().any(|line| line.starts_with("sidebar_text_size")), "the key is taken out and not written as a word: {back}");
        assert_eq!(Config::parse(&back).unwrap().ui_scale, Config::parse(start).unwrap().ui_scale, "the other keys are as they were");
    }
    assert_eq!(Pick::SidebarTextSize(None).changes(), vec![Change::Unset { table: "", key: "sidebar_text_size" }]);
}

#[test]
fn a_size_past_the_ends_is_written_as_the_nearest_end() {
    let set = apply("", &Pick::SidebarTextSize(Some(60)).changes()).unwrap();
    assert_eq!(Config::parse(&set).unwrap().sidebar_text_size, Some(SIDEBAR_TEXT_MOST), "{set}");
    let set = apply("", &Pick::SidebarTextSize(Some(2)).changes()).unwrap();
    assert_eq!(Config::parse(&set).unwrap().sidebar_text_size, Some(SIDEBAR_TEXT_LEAST), "{set}");
}

#[test]
fn the_reference_tells_sidebar_text_size() {
    let start = "| `sidebar_text_size` |";
    let row = REFERENCE.lines().find(|line| line.starts_with(start)).expect("REFERENCE.md has a row for sidebar_text_size");
    for word in ["11 to 15", "nearest end", "Sidebar icon size", "12, 13 or 14 points", "keep their height", "Sidebar text size"] {
        assert!(row.contains(word), "the row of sidebar_text_size does not say {word}: {row}");
    }
}
