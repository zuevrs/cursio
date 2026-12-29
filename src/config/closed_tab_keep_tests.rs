//! `closed_tab_keep_secs`, how long the programs of a tab that was closed stay alive in the session server for `Reopen Closed Tab`: ten minutes for a file that says nothing, 0 for the way a
//! close always was, a day at the most, and the template and the reference that carry the key. What the server and a window do with it is `server_keep_tests.rs` and
//! `workspace/closed_tab_kept_tests.rs`.

use super::*;

#[test]
fn a_file_that_says_nothing_keeps_the_programs_ten_minutes_and_a_number_of_seconds_changes_it() {
    assert_eq!(CLOSED_TAB_KEEP_SECS, 600, "ten minutes");
    assert_eq!(Config::default().closed_tab_keep_secs, CLOSED_TAB_KEEP_SECS);
    for text in ["", "scrollback = 500\n", TEMPLATE] {
        assert_eq!(Config::parse(text).unwrap().closed_tab_keep_secs, CLOSED_TAB_KEEP_SECS, "{text:?}");
    }
    assert_eq!(Config::parse("closed_tab_keep_secs = 90\n").unwrap().closed_tab_keep_secs, 90);
    assert_eq!(Config::parse("closed_tab_keep_secs = 0\n").unwrap().closed_tab_keep_secs, 0, "0 ends the programs as the tab closes, as a close always did");
    assert!(Config::parse("closed_tab_keep_secs = \"long\"\n").is_err(), "a word is no number of seconds");
}

#[test]
fn a_number_over_a_day_is_held_to_a_day() {
    const { assert!(MOST_CLOSED_TAB_KEEP_SECS == 24 * 60 * 60) };
    let typed = Config::parse("closed_tab_keep_secs = 4000000\n").unwrap();
    assert_eq!(typed.closed_tab_keep_secs, MOST_CLOSED_TAB_KEEP_SECS);
    let exact = Config::parse(&format!("closed_tab_keep_secs = {MOST_CLOSED_TAB_KEEP_SECS}\n")).unwrap();
    assert_eq!(exact.closed_tab_keep_secs, MOST_CLOSED_TAB_KEEP_SECS, "a day itself stands");
}

#[test]
fn the_template_and_the_reference_name_the_key_and_the_line_of_the_template_is_valid_when_it_is_turned_on() {
    let line = TEMPLATE.lines().find(|line| line.starts_with("# closed_tab_keep_secs = ")).expect("closed_tab_keep_secs is in the template");
    // The tables of the template are written commented out, the first of them `[font]`: a key that stands under one would be that table's.
    let table = TEMPLATE.find("\n# [font]").expect("the template has the table [font]");
    assert!(TEMPLATE.find(line).unwrap() < table, "the key stands above the first table");
    // The line as a person turns it on: the `# ` taken off.
    let config = Config::parse(&format!("{}\n", &line[2..])).unwrap();
    assert_eq!(config.closed_tab_keep_secs, CLOSED_TAB_KEEP_SECS, "{line}");
    let reference = crate::testkit::tree::read("docs/REFERENCE.md");
    let row = reference.lines().find(|line| line.starts_with("| `closed_tab_keep_secs` |")).expect("a row of docs/REFERENCE.md");
    assert!(row.contains("| `600` |"), "the row says the default: {row}");
}
