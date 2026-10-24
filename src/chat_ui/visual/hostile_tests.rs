//! Text that is not ASCII, put through what reads the cells of a table (Russian, Chinese, an emoji with a joiner, a letter apart from its accent):
//! no panic, and what comes out is cut between clusters.

use super::*;
use crate::testkit::hostile;

#[test]
fn a_cell_of_a_table_is_cut_between_clusters_to_so_many() {
    hostile::each_cut(0, |text, _| {
        let cell = format!("x{}", hostile::long_of(&text.replace(['|', '\n', '\r', '\\'], " "), MOST_CELL));
        let table = Table::parse(&format!("| {cell} |\n|---|\n| {cell} |")).expect("a table");
        for out in [&table.header[0], &table.rows[0][0]] {
            assert!(out.chars().count() <= MOST_CELL + 1, "{} letters", out.chars().count());
            hostile::assert_cut_whole(cell.trim(), MOST_CELL + 1, out);
        }
    });
}
