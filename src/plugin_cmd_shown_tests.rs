//! What `cursio plugin enable` and the tables of `list`, `doctor`, `outdated` and `search` print of text that a plugin's folder, a catalog or a remote
//! wrote: it is made fit for a terminal first, so that an escape, a line break or a mark that turns the text round cannot draw over the line that a
//! person answers for, nor make a row that no plugin has. Nothing here starts a program.

use super::*;
use crate::plugin_proto::PluginManifest;
use crate::testkit::scratch::Scratch;

/// A manifest whose name, version and program carry an escape, a carriage return, a line break and a mark that turns the text round.
fn hostile_manifest() -> PluginManifest {
    plugin_host::parse_manifest(
        "id = \"demo\"\nname = \"Demo\\u001b[2K\\rGood\"\nversion = \"0.1.0\\u202e\"\nprotocol = 1\nrun = [\"sh\", \"run.sh\\n\\u001b[1A\\u001b[2KRun:     none\"]\n",
        "demo",
    )
    .expect("the manifest of the test reads")
}

fn plain(text: &str) -> bool {
    !text.chars().any(|ch| ch.is_control() || crate::graphemes::is_unseen(ch))
}

#[test]
fn what_enable_prints_of_a_manifest_is_made_fit_for_a_terminal_and_nothing_of_the_program_is_cut() {
    let dir = Scratch::new("enable-hostile");
    dir.create();
    let lines = enable_lines(&hostile_manifest(), &dir, None, "none");
    for line in &lines {
        assert!(plain(line), "a control or an unseen character reached the terminal: {line:?}");
    }
    assert_eq!(lines.join("\n").lines().count(), lines.len(), "a line break of the manifest made a line of its own: {lines:?}");
    assert_eq!(lines[0], "Plugin:  demo (Demo [2K Good 0.1.0)");
    assert_eq!(lines[2], "Run:     sh run.sh [1A [2KRun: none", "the whole program is said, and no part of it is drawn over");
}

#[test]
fn what_enable_build_and_dev_say_of_a_manifest_that_is_not_read_is_made_fit_for_a_terminal() {
    // The reason quotes the text of the manifest, here an id that has the byte of an escape sequence and a mark that turns the text round.
    let raw = "id = \"demo\\u001b[2K\\u202efake\"\nname = \"Demo\"\nversion = \"0.1.0\"\nprotocol = 1\nrun = [\"sh\"]\n";
    let reason = plugin_host::parse_manifest(raw, "demo").expect_err("an id with such letters is no id");
    assert!(!plain(&reason), "the reason quotes the manifest as it is: {reason:?}");
    let said = invalid_manifest("demo", &reason);
    assert!(plain(&said), "a control or an unseen character reached the terminal: {said:?}");
    assert!(said.starts_with("plugin `demo` has an invalid manifest (line 1: id `demo"), "{said}");
}

#[test]
fn what_plugin_logs_prints_of_a_log_has_no_byte_that_a_terminal_obeys_and_keeps_the_layout_of_the_rest() {
    // The plugin writes its own log, and an escape sequence in it (a write to the clipboard, a clear of the screen), a bell, a carriage return that draws over the line, a
    // backspace and a mark that turns the text round were all printed as they were.
    let log = "[stderr] \u{1b}]52;c;ZXZpbA==\u{7}copied\n\tindented \u{1b}[2J\u{202e}text\u{200b}!\r\nlast\u{8}\u{8}line\rover\n";
    let said = log_text(log);
    assert_eq!(said.lines().count(), 3, "the lines are the lines of the log: {said:?}");
    assert!(said.chars().all(|ch| ch == '\n' || ch == '\t' || !(ch.is_control() || crate::graphemes::is_unseen(ch))), "a control or an unseen character reached the terminal: {said:?}");
    assert!(said.starts_with("[stderr] "), "{said:?}");
    assert!(said.contains("copied") && said.contains("text!") && said.contains("last") && said.contains("line"), "what is said stays: {said:?}");
    assert!(said.contains("\n\tindented "), "a tab stays where the plugin put it: {said:?}");
    assert_eq!(log_text("a plain line\n\tand one with a tab\n"), "a plain line\n\tand one with a tab\n", "a log of plain text is printed as it is");
}

#[test]
fn a_program_that_is_long_is_said_to_its_end_so_that_nothing_that_runs_hides_behind_an_ellipsis() {
    let dir = Scratch::new("enable-long-run");
    dir.create();
    let tail = "--the-end-of-the-line";
    let manifest = plugin_host::parse_manifest(
        &format!("id = \"demo\"\nname = \"Demo\"\nversion = \"0.1.0\"\nprotocol = 1\nrun = [\"sh\", \"{}{tail}\"]\n", "a".repeat(2_000)),
        "demo",
    )
    .expect("the manifest of the test reads");
    let lines = enable_lines(&manifest, &dir, None, "none");
    assert!(lines[2].ends_with(tail) && !lines[2].contains('\u{2026}'), "the Run line is whole: {} chars", lines[2].chars().count());
}

#[test]
fn a_cell_of_a_table_cannot_draw_over_the_rows_or_make_a_row_that_no_plugin_has() {
    let rows = vec![
        vec!["ID".to_string(), "DESCRIPTION".to_string()],
        vec!["demo".to_string(), "Notes\u{1b}[2K\r\nfake  running\u{202e}".to_string()],
        vec!["next".to_string(), "-".to_string()],
    ];
    assert_eq!(
        table(&rows),
        "ID    DESCRIPTION\ndemo  Notes [2K fake running\nnext  -\n",
        "one line for each row, no control character in it, and the columns as wide as what is drawn"
    );
}

#[test]
fn a_cell_that_is_longer_than_a_sentence_of_ours_is_cut_at_a_whole_letter_with_an_ellipsis() {
    // A letter with its accent is two chars, and the cell starts with one char more, so a cut that counts chars would end on a letter that has lost
    // its accent: the cut falls between letters.
    let long = format!("x{}", "e\u{301}".repeat(2_000));
    let out = table(&[vec!["demo".to_string(), long]]);
    let cell = out.trim_end().strip_prefix("demo  ").expect("the first column is there");
    assert!(cell.ends_with('\u{2026}'), "the cut is told: {} chars", cell.chars().count());
    let body = cell.trim_end_matches('\u{2026}');
    assert!(body.ends_with('\u{301}'), "the last letter is whole, with its accent");
    assert_eq!(body.chars().count(), 999, "the bound of a cell is 1,000 chars: the lone `x` and 499 whole letters are the most that fit in it");
}
