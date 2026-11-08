//! The key `[terminal] cursor_trail` (build186, l3): a cursor that jumped leaves a short trail of fading cells. Off until the file says on, a value that is no
//! boolean is a mistake of the file that is told and leaves the trail off, the template names the key at its default in the table it belongs to, the reference
//! says what it does, and the setting is a switch of the Terminal page that writes this key and no other.

use super::*;

const REFERENCE: &str = include_str!("../../docs/REFERENCE.md");

#[test]
fn a_file_that_says_nothing_leaves_no_trail() {
    assert!(!Config::default().terminal.cursor_trail);
    assert!(!Config::parse("").unwrap().terminal.cursor_trail);
    assert!(!Config::parse("[terminal]\ncursor_fade = false\ncursor_blink = \"on\"\n").unwrap().terminal.cursor_trail, "the other cursor keys do not turn it on");
}

#[test]
fn the_file_turns_it_on_and_off() {
    assert!(Config::parse("[terminal]\ncursor_trail = true\n").unwrap().terminal.cursor_trail);
    assert!(!Config::parse("[terminal]\ncursor_trail = false\n").unwrap().terminal.cursor_trail);
}

#[test]
fn the_template_names_the_key_off_in_the_terminal_table_and_the_reference_says_what_it_does() {
    let template = TEMPLATE;
    let table = template.find("[terminal]").expect("the template has the table");
    let line = template.find("# cursor_trail = false").expect("the template names the key at its default");
    assert!(line > table, "the key is in the [terminal] table");
    assert!(!template.contains("\ncursor_trail ="), "and is a comment, not a setting that was made");
    assert!(!Config::parse(template).unwrap().terminal.cursor_trail, "the template as it is leaves the trail off");
    let row = REFERENCE.lines().find(|line| line.starts_with("| `[terminal]` |")).expect("the [terminal] row of docs/REFERENCE.md");
    assert!(row.contains("`cursor_trail` (off unless asked for)"), "{row}");
    assert!(row.contains("160 ms") && row.contains("another row, or more than three cells"), "the row says when it jumps and how long it is seen");
}

#[test]
fn the_switch_of_the_page_writes_this_key_and_only_this_key() {
    use crate::config_edit::{Change, Pick, Setting};
    assert_eq!(Pick::CursorTrail(true).changes(), [Change::Set { table: "terminal", key: "cursor_trail", value: Setting::Bool(true) }]);
    assert_eq!(Pick::CursorTrail(false).changes(), [Change::Set { table: "terminal", key: "cursor_trail", value: Setting::Bool(false) }]);
}
