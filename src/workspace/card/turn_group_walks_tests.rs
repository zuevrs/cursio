//! What the list of the turn costs, counted where the files of the turn are really walked (`walked::Files::walk`) and not where a counter was put by hand (b3012). The test of `tests` that says
//! the rows that are folders are placed without a walk for each of them counts the looks that two lines make (`FOLDER_LOOKS`), so a slow walk that any other line made would pass it. Every
//! walk over the files of the turn goes through `Files::walk`, which counts each file it gives, so a walk made for each row, by whatever line, is a count that grows with the square of the rows.

use super::*;
use crate::gitops::File;

fn untracked(path: &str) -> Row {
    Row { group: Group::Untracked, file: File { path: path.into(), untracked: true, ..File::default() }, settled: false }
}

/// How many files of the turn were looked at to make the sections of `rows`.
fn walks_to_place(rows: &[Row], turn: &[String]) -> usize {
    FILE_WALKS.with(|walks| walks.set(0));
    let _ = sections(rows, turn);
    FILE_WALKS.with(std::cell::Cell::get)
}

/// A turn of `n` files, each in a folder of its own that git lists as one row, and with them `n` folders of git that the turn did not touch and `n` files that it did not: the three kinds of
/// row that ask whether a path is of the turn.
fn list_of(n: usize) -> (Vec<Row>, Vec<String>) {
    let turn: Vec<String> = (0..n).map(|at| format!("packages/pkg{at:05}/src/lib.rs")).collect();
    let mut rows: Vec<Row> = (0..n).map(|at| untracked(&format!("packages/pkg{at:05}/"))).collect();
    rows.extend((0..n).map(|at| untracked(&format!("elsewhere/dir{at:05}/"))));
    rows.extend((0..n).map(|at| untracked(&format!("loose{at:05}.rs"))));
    (rows, turn)
}

#[test]
fn the_files_of_the_turn_are_walked_for_the_whole_list_and_not_once_for_each_row() {
    let walks = |n: usize| {
        let (rows, turn) = list_of(n);
        walks_to_place(&rows, &turn)
    };
    let (few, many) = (walks(250), walks(1_000));
    assert!(many <= 3 * 1_000, "{many} files looked at to place 3,000 rows from a turn of 1,000 files: some row walked them again ({few} for 750 rows)");
    assert!(many <= 5 * few, "four times the rows, {many} looks after {few}: the work grows with the square of them");
}

#[test]
fn a_list_that_has_no_row_that_is_a_folder_never_makes_the_folders_of_the_turn() {
    // The folders of the turn are made when the first row that is a folder asks (`in_turn`), so a list of files only costs the one walk that names the files of the turn.
    let turn: Vec<String> = (0..400).map(|at| format!("packages/pkg{at:05}/src/lib.rs")).collect();
    let rows: Vec<Row> = (0..400).map(|at| untracked(&format!("packages/pkg{at:05}/src/lib.rs"))).collect();
    assert_eq!(walks_to_place(&rows, &turn), turn.len());
    // And one row that is a folder makes them, once: the walk that names the files and the walk that makes the folders, however many rows are folders after it.
    let mut with_folder = rows.clone();
    with_folder.extend((0..400).map(|at| untracked(&format!("packages/pkg{at:05}/"))));
    assert_eq!(walks_to_place(&with_folder, &turn), 2 * turn.len());
}
