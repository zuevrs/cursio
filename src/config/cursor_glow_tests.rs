//! The key `[terminal] cursor_glow` (b2511): a cursor that is drawn solid has a soft glow in its own colour behind it, and the glow brightens when the keyboard comes to a pane. Off until
//! the file says on, a value that is no boolean is a mistake of the file that is told and leaves the glow off, the template names the key at its default in the table it belongs to, the
//! reference says what it does, the cursor's keys carry it to a pane, and the setting is a switch of the Terminal page that writes this key and no other.

use super::*;

const REFERENCE: &str = include_str!("../../docs/REFERENCE.md");

#[test]
fn a_file_that_says_nothing_has_no_glow() {
    assert!(!Config::default().terminal.cursor_glow);
    assert!(!Config::parse("").unwrap().terminal.cursor_glow);
    assert!(!Config::parse("[terminal]\ncursor_fade = false\ncursor_trail = true\n").unwrap().terminal.cursor_glow, "the other cursor keys do not turn it on");
}

#[test]
fn the_file_turns_it_on_and_off() {
    assert!(Config::parse("[terminal]\ncursor_glow = true\n").unwrap().terminal.cursor_glow);
    assert!(!Config::parse("[terminal]\ncursor_glow = false\n").unwrap().terminal.cursor_glow);
}

#[test]
fn the_template_names_the_key_off_in_the_terminal_table_and_the_reference_says_what_it_does() {
    let template = TEMPLATE;
    let table = template.find("[terminal]").expect("the template has the table");
    let line = template.find("# cursor_glow = false").expect("the template names the key at its default");
    assert!(line > table, "the key is in the [terminal] table");
    assert!(!template.contains("\ncursor_glow ="), "and is a comment, not a setting that was made");
    assert!(!Config::parse(template).unwrap().terminal.cursor_glow, "the template as it is leaves the glow off");
    let row = REFERENCE.lines().find(|line| line.starts_with("| `[terminal]` |")).expect("the [terminal] row of docs/REFERENCE.md");
    assert!(row.contains("`cursor_glow` (off unless asked for)"), "{row}");
    assert!(row.contains("half a second") && row.contains("flash"), "the row says what the glow does and for how long it flashes");
}

#[test]
fn the_switch_of_the_page_writes_this_key_and_only_this_key() {
    use crate::config_edit::{Change, Pick, Setting};
    assert_eq!(Pick::CursorGlow(true).changes(), [Change::Set { table: "terminal", key: "cursor_glow", value: Setting::Bool(true) }]);
    assert_eq!(Pick::CursorGlow(false).changes(), [Change::Set { table: "terminal", key: "cursor_glow", value: Setting::Bool(false) }]);
}
