//! Which tables are grids of short cells (`build155_thread_holds_from_tern`, C1). `all_cells_short` says that a text has a table and that every
//! cell of every table in it is short: a date, a hash, a number with its unit, a name. Such a table is set with each cell on one line
//! (`code_blocks::prose_style_for`); one sentence in one cell makes it a table of prose, which wraps. The window's side of it is
//! `window_tests/table_cells.rs`.

use super::all_cells_short;

#[test]
fn a_table_of_dates_hashes_and_numbers_is_a_grid() {
    let log = "| Date | Commit |\n| --- | --- |\n| 2026-11-05 | 9fceb02d3a1b4c5d6e7f8a9b0c1d2e3f4a5b6c7d |\n| 2026-11-04 | 0a1b2c3 |\n";
    assert!(all_cells_short(log));
    // The outer pipes are optional, and so is the colon of an aligned column.
    assert!(all_cells_short("Date | Size\n:-- | --:\n2026-11-05 | 12.5 MB\nNov 5, 2026 | 3 files\n"));
    // A digest of sixty-four letters is one cell and a short one: it is exactly what must not be cut in the middle.
    assert!(all_cells_short(&format!("| Digest |\n| --- |\n| {} |\n", "a1b2".repeat(16))));
}

#[test]
fn a_sentence_in_any_cell_makes_the_table_one_of_prose() {
    let notes = "| Date | What happened |\n| --- | --- |\n| 2026-11-05 | The build was red for two hours |\n";
    assert!(!all_cells_short(notes), "seven words are a sentence");
    // The head counts as well as the rows, and so does a cell of the last row.
    assert!(!all_cells_short("| Date | What happened to the build |\n| --- | --- |\n| 2026-11-05 | red |\n"));
    assert!(!all_cells_short("| Date | State |\n| --- | --- |\n| 2026-11-05 | red |\n| 2026-11-04 | it went red and stayed so |\n"));
    // A cell that is long without a space in it is a long one too: a path that fills a screen is not a date.
    assert!(!all_cells_short(&format!("| Path |\n| --- |\n| {} |\n", "a".repeat(65))));
}

#[test]
fn every_table_of_the_text_must_be_a_grid() {
    let grid = "| Date | Commit |\n| --- | --- |\n| 2026-11-05 | 0a1b2c3 |\n";
    let prose = "| Option | What it does |\n| --- | --- |\n| `--force` | takes the task away even if it holds work |\n";
    assert!(all_cells_short(&format!("Two tables:\n\n{grid}\nand\n\n{grid}")));
    assert!(!all_cells_short(&format!("{grid}\nand\n\n{prose}")), "a table of prose among them: the text is set as it was");
}

#[test]
fn what_is_no_table_is_no_grid() {
    assert!(!all_cells_short(""), "nothing is not a grid");
    assert!(!all_cells_short("a | b | c\nis a line with pipes in it, and no table\n"));
    assert!(!all_cells_short("# A heading\n\nand a paragraph\n"));
    // A table in a block of code is code.
    assert!(!all_cells_short("```\n| Date | Commit |\n| --- | --- |\n| 2026-11-05 | 0a1b2c3 |\n```\n"));
    // A table that is still being said: its head and delimiter row are there, and its first row is half of one.
    assert!(all_cells_short("| Date | Commit |\n| --- | --- |\n| 2026-11-05 | 0a1b"));
}

#[test]
fn an_escaped_pipe_is_inside_a_cell_and_no_edge_of_one() {
    assert!(all_cells_short("| Pattern | Matches |\n| --- | --- |\n| a\\|b | yes |\n"));
    assert!(!all_cells_short("| Pattern | Matches |\n| --- | --- |\n| a\\|b\\|c\\|d\\|e\\|f | one two three four five |\n"), "five words in one cell");
}
