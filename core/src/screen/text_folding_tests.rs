//! The table that `cursio screen windows` prints: the name of an app and the title of a window are in columns of cells, counted as a terminal
//! gives them (a han takes two, a mark that goes on its letter none), and not in `char`s. A title in Russian is one cell for each letter.
use super::*;
use crate::testkit::text_folding_pairs::{self as pairs, COLUMN_NAMES};

fn window(id: u32, title: &str) -> Window {
    Window { id, pid: 1, app: "App".into(), title: title.into(), layer: 0, alpha: 1.0, x: 10.0, y: 20.0, width: 800.0, height: 600.0 }
}

#[test]
fn the_table_of_windows_has_each_column_at_one_cell_in_every_row_whatever_room_a_title_takes() {
    // A title of forty han is eighty cells and is cut to what the column holds.
    let long = "\u{65e5}".repeat(40);
    let windows: Vec<Window> = COLUMN_NAMES.iter().copied().chain([long.as_str()]).enumerate().map(|(n, title)| window(n as u32 + 1, title)).collect();
    let text = table(&windows);
    let at: Vec<usize> = text.lines().skip(1).map(|line| pairs::cell_of(line, "10,20")).collect();
    assert!(at.windows(2).all(|two| two[0] == two[1]), "the position starts at one cell in every row: {at:?}\n{text}");
}
