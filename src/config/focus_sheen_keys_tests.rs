//! `focus_border_sheen` (b3448): the rim light of the line round the pane that has the keyboard. The window is as it always was unless the file says true, a word
//! that is not a yes or a no is told and not guessed at, and the reference has the row (Settings has no row for the key any more). The window that reads it has its own tests
//! (`workspace/focus_sheen_tests.rs`).

use super::*;

const REFERENCE: &str = include_str!("../../docs/REFERENCE.md");

fn row_of(key: &str) -> &'static str {
    let start = format!("| `{key}` |");
    REFERENCE.lines().find(|line| line.starts_with(&start)).unwrap_or_else(|| panic!("REFERENCE.md has no row for `{key}`"))
}

#[test]
fn the_sheen_is_off_unless_the_file_says_true() {
    assert!(!Config::default().focus_border_sheen);
    assert!(!Config::parse("").unwrap().focus_border_sheen);
    assert!(Config::parse("focus_border_sheen = true").unwrap().focus_border_sheen);
    assert!(!Config::parse("focus_border_sheen = false").unwrap().focus_border_sheen);
    assert!(Config::parse("focus_border_sheen = \"yes\"").is_err(), "a word is not a yes or a no");
}

#[test]
fn the_sheen_is_said_in_the_template_in_a_comment_and_written_by_nothing_else() {
    let line: String = TEMPLATE.lines().filter(|line| line.starts_with("# focus_border_sheen")).map(|line| format!("{}\n", &line[2..])).collect();
    assert_eq!(line.lines().count(), 1);
    assert!(!Config::parse(&line).unwrap().focus_border_sheen, "the template's line is the default");
    assert!(!TEMPLATE.lines().any(|line| line.starts_with("focus_border_sheen")), "nothing is written until the switch is pressed");
}

#[test]
fn the_reference_has_a_row_for_the_sheen_that_gives_its_default() {
    let row = row_of("focus_border_sheen");
    assert!(row.contains("`false`"), "the row of focus_border_sheen gives no default: {row}");
}
