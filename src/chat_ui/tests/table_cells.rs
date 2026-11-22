//! A table copied as cells (b3391). The sign under a table puts it on the clipboard as Markdown, which is what the answer wrote; a sheet, or a table of a document, takes
//! cells: a second item, `Copy as cells`, puts the table as one line for each row and a tab between the cells. A pipe or a comma in a cell is no mark of the form, so the cells stay whole.

use super::super::code_blocks::table_cells;
use gpui_kit::component::text::TableData;

fn cells(headers: &[&str], rows: &[&[&str]]) -> TableData {
    TableData {
        headers: headers.iter().map(|cell| cell.to_string()).collect(),
        rows: rows.iter().map(|row| row.iter().map(|cell| cell.to_string()).collect()).collect(),
        ..TableData::default()
    }
}

#[test]
fn a_table_is_copied_as_cells_with_a_tab_between_cells_and_a_pipe_or_a_comma_in_a_cell_stays_whole() {
    let table = cells(&["Name", "Note, short"], &[&["a|b", "1,5"], &["last", "x"]]);
    assert_eq!(table_cells(&table), "Name\tNote, short\na|b\t1,5\nlast\tx");
    // A cell that has a tab or a line break in it would break the form that the cells are copied in: they are a space, and the cell is still one.
    let table = cells(&["Command", "Said"], &[&["git\tstatus", "two\nlines"]]);
    assert_eq!(table_cells(&table), "Command\tSaid\ngit status\ttwo lines");
    // A table that is still streaming in may have a row that is short: the cells that it has are the ones that are copied, and no tab is made up.
    let table = cells(&["a", "b", "c"], &[&["1"], &["2", "3", "4"]]);
    assert_eq!(table_cells(&table), "a\tb\tc\n1\n2\t3\t4");
}
