//! The key `[terminal] cursor_glide`: a cursor that moves goes from its cell to the next in a smooth move. Off until the file says on, a value that is no boolean is a mistake of the
//! file that is told and leaves the glide off, the template names the key at its default in the table it belongs to, the reference says what it does, the cursor's keys carry it to a
//! pane, and the setting is a switch of the Terminal page that writes this key and no other.

use super::*;

const REFERENCE: &str = include_str!("../../docs/REFERENCE.md");

#[test]
fn a_file_that_says_nothing_has_no_glide() {
    assert!(!Config::default().terminal.cursor_glide);
    assert!(!Config::parse("").unwrap().terminal.cursor_glide);
    assert!(!Config::parse("[terminal]\ncursor_glow = true\ncursor_trail = true\n").unwrap().terminal.cursor_glide, "the other cursor keys do not turn it on");
}

#[test]
fn the_file_turns_it_on_and_off() {
    assert!(Config::parse("[terminal]\ncursor_glide = true\n").unwrap().terminal.cursor_glide);
    assert!(!Config::parse("[terminal]\ncursor_glide = false\n").unwrap().terminal.cursor_glide);
}

#[test]
fn a_word_that_is_no_yes_or_no_is_a_mistake_of_its_own_line_and_the_rest_of_the_file_is_kept() {
    assert!(Config::parse("[terminal]\ncursor_glide = \"smooth\"\n").is_err(), "a word is not a yes or a no");
    let text = "[terminal]\nscrollback = 777\ncursor_glide = \"smooth\"\ncopy_on_select = true\n";
    let (config, left_out) = Config::parse_keeping_the_good_keys(text).unwrap();
    assert_eq!((config.terminal.scrollback, config.terminal.copy_on_select, config.terminal.cursor_glide), (777, true, false));
    assert_eq!(left_out.len(), 1, "{left_out:?}");
    assert!(left_out[0].key.contains("cursor_glide"), "{left_out:?}");
}

#[test]
fn the_template_names_the_key_off_in_the_terminal_table_and_the_reference_names_it() {
    let template = TEMPLATE;
    let table = template.find("[terminal]").expect("the template has the table");
    let line = template.find("# cursor_glide = false").expect("the template names the key at its default");
    assert!(line > table, "the key is in the [terminal] table");
    assert!(!template.contains("\ncursor_glide ="), "and is a comment, not a setting that was made");
    assert!(!Config::parse(template).unwrap().terminal.cursor_glide, "the template as it is leaves the glide off");
    let row = REFERENCE.lines().find(|line| line.starts_with("| `[terminal]` |")).expect("the [terminal] row of docs/REFERENCE.md");
    assert!(row.contains("`cursor_glide`"), "the reference names the key: {row}");
}

#[test]
fn the_switch_of_the_page_writes_this_key_and_only_this_key() {
    use crate::config_edit::{Change, Pick, Setting};
    assert_eq!(Pick::CursorGlide(true).changes(), [Change::Set { table: "terminal", key: "cursor_glide", value: Setting::Bool(true) }]);
    assert_eq!(Pick::CursorGlide(false).changes(), [Change::Set { table: "terminal", key: "cursor_glide", value: Setting::Bool(false) }]);
}
