//! `pane_buttons_at_rest` (b3452): the tools of a pane's head kept in sight, faint, while the pointer is elsewhere. The window is as it always was unless the file says true,
//! a word that is not a yes or a no is told and not guessed at, the switch of Settings writes the key once and leaves the rest of the file as the person wrote it, and the
//! reference has the row. The window that reads it has its own tests (`workspace/pane_buttons_rest_tests.rs`).

use super::*;
use crate::config_edit::{Pick, apply};

const REFERENCE: &str = include_str!("../../docs/REFERENCE.md");

fn row_of(key: &str) -> &'static str {
    let start = format!("| `{key}` |");
    REFERENCE.lines().find(|line| line.starts_with(&start)).unwrap_or_else(|| panic!("REFERENCE.md has no row for `{key}`"))
}

#[test]
fn the_tools_wait_for_the_pointer_unless_the_file_says_true() {
    assert!(!Config::default().pane_buttons_at_rest);
    assert!(!Config::parse("").unwrap().pane_buttons_at_rest);
    assert!(Config::parse("pane_buttons_at_rest = true").unwrap().pane_buttons_at_rest);
    assert!(!Config::parse("pane_buttons_at_rest = false").unwrap().pane_buttons_at_rest);
    assert!(Config::parse("pane_buttons_at_rest = \"faint\"").is_err(), "a word is not a yes or a no");
}

#[test]
fn the_key_is_said_in_the_template_in_a_comment_and_written_by_nothing_else() {
    let line: String = TEMPLATE.lines().filter(|line| line.starts_with("# pane_buttons_at_rest")).map(|line| format!("{}\n", &line[2..])).collect();
    assert_eq!(line.lines().count(), 1);
    assert!(!Config::parse(&line).unwrap().pane_buttons_at_rest, "the template's line is the default");
    assert!(!TEMPLATE.lines().any(|line| line.starts_with("pane_buttons_at_rest")), "nothing is written until the switch is pressed");
}

#[test]
fn the_switch_writes_its_key_once_and_it_is_read_back_and_leaves_the_rest_of_the_file() {
    for start in [TEMPLATE, "font_size = 14\n", ""] {
        let on = apply(start, &Pick::PaneButtonsAtRest(true).changes()).unwrap();
        assert!(Config::parse(&on).unwrap().pane_buttons_at_rest, "{on}");
        assert_eq!(on.lines().filter(|line| line.starts_with("pane_buttons_at_rest = ")).count(), 1, "{on}");
        let off = apply(&on, &Pick::PaneButtonsAtRest(false).changes()).unwrap();
        assert!(!Config::parse(&off).unwrap().pane_buttons_at_rest, "{off}");
        assert_eq!(off.lines().filter(|line| line.starts_with("pane_buttons_at_rest = ")).count(), 1, "{off}");
    }
    let start = "# my own note\nfont_size = 14\n\n[notifications]\nenabled = true\n";
    let on = apply(start, &Pick::PaneButtonsAtRest(true).changes()).unwrap();
    for kept in ["# my own note", "font_size = 14", "[notifications]", "enabled = true"] {
        assert!(on.contains(kept), "{kept} is gone from\n{on}");
    }
}

#[test]
fn the_reference_has_a_row_that_gives_its_default() {
    let row = row_of("pane_buttons_at_rest");
    assert!(row.contains("`false`"), "the row of pane_buttons_at_rest gives no default: {row}");
}
