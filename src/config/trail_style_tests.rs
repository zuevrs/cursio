//! The key `[terminal] cursor_trail_style`: which of the named looks a cursor's trail has when `cursor_trail` is on. The cells (the trail as it always was) for a file that says nothing,
//! every look read by its word in any case, with or without its dashes, a word that is none is the cells with a note and never a refused file, the template names the key at its default
//! in the table it belongs to, the reference says what it does, and the setting writes this key and no other (the cursor's keys that carry it to a pane are tested with the cursor kit).

use super::*;
use crate::config_edit::{Change, Pick, Setting, apply};

const REFERENCE: &str = include_str!("../../docs/REFERENCE.md");

fn style_of(text: &str) -> TrailStyle {
    Config::parse(&format!("[terminal]\ncursor_trail_style = {text}\n")).unwrap().terminal.cursor_trail_style
}

#[test]
fn a_file_that_says_nothing_keeps_the_cells() {
    for text in ["", "[terminal]\ncursor_trail = true\n", TEMPLATE] {
        assert_eq!(Config::parse(text).unwrap().terminal.cursor_trail_style, TrailStyle::Cells, "{text:?}");
    }
    assert_eq!(Config::default().terminal.cursor_trail_style, TrailStyle::Cells);
}

#[test]
fn every_look_is_read_by_its_word_in_any_case_with_or_without_its_dashes() {
    for style in TrailStyle::ALL {
        let word = style.word();
        assert_eq!(style_of(&format!("\"{word}\"")), style, "{word}");
        assert_eq!(style_of(&format!("\"{}\"", word.to_uppercase())), style, "{word} in capitals");
        assert_eq!(style_of(&format!("\" {} \"", word.replace('-', " "))), style, "{word} with spaces");
        assert_eq!(style_of(&format!("\"{}\"", word.replace('-', "_"))), style, "{word} with underscores");
        assert_eq!(style_of(&format!("\"{}\"", word.replace('-', ""))), style, "{word} with no dashes");
        assert_eq!(TrailStyle::from_word(word), Some(style));
    }
    assert_eq!(style_of("\"BlazeTapered\""), TrailStyle::BlazeTapered, "the name as Rex Beta spells it");
}

#[test]
fn the_words_of_the_looks_are_all_different() {
    let mut seen = std::collections::BTreeSet::new();
    for style in TrailStyle::ALL {
        assert!(seen.insert(style.word()), "{} names two looks", style.word());
    }
    assert_eq!(seen.len(), 10, "ten looks: the cells and nine named ones");
}

#[test]
fn a_value_that_is_no_look_is_the_cells_with_a_note_and_the_keys_beside_it_are_read() {
    for text in ["\"shiny\"", "\"\"", "3", "1.5", "true", "[\"comet\"]", "{ a = 1 }"] {
        let config = Config::parse(&format!("[terminal]\ncursor_trail_style = {text}\ncursor_trail = true\n")).unwrap();
        assert_eq!(config.terminal.cursor_trail_style, TrailStyle::Cells, "cursor_trail_style = {text}");
        assert!(config.terminal.cursor_trail, "the keys beside it are read: cursor_trail_style = {text}");
    }
}

#[test]
fn the_template_names_the_key_at_the_cells_in_the_terminal_table_and_the_reference_says_what_it_does() {
    let table = TEMPLATE.find("[terminal]").expect("the template has the table");
    let line = TEMPLATE.find("# cursor_trail_style = \"cells\"").expect("the template names the key at its default");
    assert!(line > table, "the key is in the [terminal] table");
    assert!(!TEMPLATE.contains("\ncursor_trail_style ="), "and is a comment, not a setting that was made");
    // The line as a person turns it on: the `# ` taken off.
    let on = TEMPLATE.lines().find(|line| line.starts_with("# cursor_trail_style = ")).expect("the line");
    let config = Config::parse(&format!("[terminal]\n{}\n", &on[2..])).unwrap();
    assert_eq!(config.terminal.cursor_trail_style, TrailStyle::Cells, "{on}");
    let row = REFERENCE.lines().find(|line| line.starts_with("| `[terminal]` |")).expect("the [terminal] row of docs/REFERENCE.md");
    assert!(row.contains("`cursor_trail_style`"), "{row}");
    for style in TrailStyle::ALL {
        assert!(row.contains(style.word()), "the reference names the look {}", style.word());
    }
}

#[test]
fn the_choice_of_the_page_writes_this_key_and_only_this_key() {
    for style in TrailStyle::ALL {
        assert_eq!(
            Pick::CursorTrailStyle(style).changes(),
            [Change::Set { table: "terminal", key: "cursor_trail_style", value: Setting::Text(style.word().to_string()) }]
        );
        let text = apply("[terminal]\ncursor_trail = true\n", &Pick::CursorTrailStyle(style).changes()).unwrap();
        let config = Config::parse(&text).unwrap();
        assert_eq!(config.terminal.cursor_trail_style, style);
        assert!(config.terminal.cursor_trail, "the switch beside it is as it was");
    }
}
