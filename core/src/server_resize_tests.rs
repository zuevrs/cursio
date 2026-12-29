//! Fewer rows keep the prompt row (b229). Tern lost it twice: a window made shorter, and the line that a person types at (the prompt of a
//! shell, the input box of an agent) went out at the bottom while the output above it stayed. The server's pane is an `alacritty_terminal`
//! grid, and what it does when the rows are fewer is: the lines that no longer fit go out at the TOP, into the history, so that the line of
//! the cursor stays on the screen. These pin that, at the server, where a window that attaches reads the screen from.
//! The panes are the server's test panes (no program, no terminal), as in `server_light_tests.rs`.

use super::light_tests::{feed, pane_of, say};
use super::*;
use alacritty_terminal::index::{Column, Line};

const COLS: u16 = 40;

/// The text of each row of the screen the pane holds, without the blanks at the end.
fn screen(pane: &Pane) -> Vec<String> {
    let inner = lock(&pane.inner);
    let grid = inner.term.grid();
    (0..grid.screen_lines() as i32).map(|row| row_text(grid, row)).collect()
}

/// What went out at the top: the rows of the history from the oldest to the newest.
fn history(pane: &Pane) -> Vec<String> {
    let inner = lock(&pane.inner);
    let grid = inner.term.grid();
    (-(grid.history_size() as i32)..0).map(|row| row_text(grid, row)).collect()
}

fn row_text(grid: &alacritty_terminal::grid::Grid<alacritty_terminal::term::cell::Cell>, row: i32) -> String {
    (0..grid.columns()).map(|col| grid[Line(row)][Column(col)].c).collect::<String>().trim_end().to_string()
}

/// Where the cursor is: its row on the screen and its column.
fn cursor(pane: &Pane) -> (i32, usize) {
    let inner = lock(&pane.inner);
    let point = inner.term.grid().cursor.point;
    (point.line.0, point.column.0)
}

fn to_rows(pane: &Pane, rows: u16) {
    let mut inner = lock(&pane.inner);
    let size = Size { cols: COLS, rows, ..inner.size };
    resize(pane, &mut inner, size);
}

/// A screen of `rows` rows whose last row is the prompt: the rows above are numbered, the cursor stands after what is typed.
fn with_the_prompt_last(pane: &Pane, rows: u16) {
    let mut out = Vec::new();
    for n in 0..rows - 1 {
        say(&mut out, format!("row {n}\r\n"));
    }
    say(&mut out, "> fix the build");
    feed(pane, &out);
}

#[test]
fn a_screen_made_shorter_keeps_the_prompt_on_its_last_row_and_what_goes_out_goes_at_the_top() {
    let server = Server::new_test_server();
    let (pane, _inputs) = pane_of(&server, 1, 1_000, COLS, 30);
    with_the_prompt_last(&pane, 30);
    assert_eq!(screen(&pane)[29], "> fix the build", "the screen to begin with has the prompt on its last row");
    assert_eq!(cursor(&pane), (29, 15));

    to_rows(&pane, 20);

    let rows = screen(&pane);
    assert_eq!(rows.len(), 20);
    assert_eq!(rows[19], "> fix the build", "the prompt is still the last row that is seen");
    assert_eq!(rows[18], "row 28", "and the row above it is the one that was above it");
    assert_eq!(rows[0], "row 10", "ten rows went out, so the screen begins with the eleventh");
    assert_eq!(cursor(&pane), (19, 15), "the cursor stays where it was typing");
    assert_eq!(history(&pane), (0..10).map(|n| format!("row {n}")).collect::<Vec<_>>(), "the ten rows that went out are the top ten, in order");
}

#[test]
fn a_screen_made_shorter_by_one_row_at_a_time_keeps_the_prompt_last_each_time() {
    let server = Server::new_test_server();
    let (pane, _inputs) = pane_of(&server, 2, 1_000, COLS, 30);
    with_the_prompt_last(&pane, 30);
    for rows in (10..30).rev() {
        to_rows(&pane, rows);
        let seen = screen(&pane);
        assert_eq!(seen.len(), rows as usize);
        assert_eq!(seen[rows as usize - 1], "> fix the build", "at {rows} rows");
        assert_eq!(cursor(&pane), (rows as i32 - 1, 15), "at {rows} rows");
    }
    assert_eq!(history(&pane), (0..20).map(|n| format!("row {n}")).collect::<Vec<_>>(), "nothing that went out was lost on the way");
}

#[test]
fn a_prompt_with_lines_under_it_is_kept_on_the_screen_when_there_are_fewer_rows() {
    // An agent's input box has its own status lines beneath it, and the cursor stands in the box and not on the last row.
    let server = Server::new_test_server();
    let (pane, _inputs) = pane_of(&server, 3, 1_000, COLS, 30);
    let mut out = Vec::new();
    for n in 0..27 {
        say(&mut out, format!("row {n}\r\n"));
    }
    say(&mut out, "> fix the build\r\n? for shortcuts\r\nmodel: the usual\x1b[2A\x1b[16G");
    feed(&pane, &out);
    assert_eq!(cursor(&pane), (27, 15));

    to_rows(&pane, 20);

    let rows = screen(&pane);
    let (line, column) = cursor(&pane);
    assert!((0..20).contains(&line), "the cursor is on the screen: row {line}");
    assert_eq!(column, 15);
    assert_eq!(rows[line as usize], "> fix the build", "and the row it stands on is the prompt");
    assert!(history(&pane).iter().all(|row| row != "> fix the build"), "the prompt is not one of the rows that went out");
}
