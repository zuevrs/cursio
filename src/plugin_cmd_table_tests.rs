//! The columns of the tables that `cursio plugin` prints line up by the cells that the letters take on a terminal, and not by their number: a wide letter (a Japanese one) takes two cells, a
//! flag takes two, and a mark that sits on the letter before it (the accent of an `e` written in two parts) takes none. Counted by `char`s, a row with such letters in it pushed every column after it
//! out of line with the rest.

use super::table;

/// The rows of the table, each cell with the cells that it takes, counted here by hand and not by the code that is tried: five Japanese letters are ten cells, three are six, a flag is two, and an `e`
/// with its accent written apart is one.
const ROWS: [[(&str, usize); 3]; 4] = [
    [("ID", 2), ("NAME", 4), ("STATE", 5)],
    [("pr-watch", 8), ("PR Watch", 8), ("on", 2)],
    [("\u{30d7}\u{30e9}\u{30b0}\u{30a4}\u{30f3}", 10), ("\u{65e5}\u{672c}\u{8a9e}", 6), ("\u{1f1ef}\u{1f1f5}", 2)],
    [("cafe\u{301}", 4), ("re\u{301}sume\u{301}", 6), ("off", 3)],
];

#[test]
fn every_column_begins_at_the_same_cell_in_every_row_whatever_letters_the_cells_hold() {
    let rows: Vec<Vec<String>> = ROWS.iter().map(|row| row.iter().map(|(text, _)| text.to_string()).collect()).collect();
    let widest = |column: usize| ROWS.iter().map(|row| row[column].1).max().expect("a row");
    let mut expected = String::new();
    for row in ROWS {
        let (first, second, last) = (row[0], row[1], row[2]);
        let line = format!("{}{}{}{}{}", first.0, " ".repeat(widest(0) - first.1 + 2), second.0, " ".repeat(widest(1) - second.1 + 2), last.0);
        expected.push_str(line.trim_end());
        expected.push('\n');
    }
    assert_eq!(table(&rows), expected);
}

#[test]
fn a_table_of_plain_letters_is_as_it_was() {
    let rows = vec![vec!["ID".to_string(), "STATE".to_string()], vec!["pr-watch".to_string(), "on".to_string()], vec!["a".to_string()]];
    assert_eq!(table(&rows), "ID        STATE\npr-watch  on\na\n");
}
