//! What omp's `table` is drawn from. omp describes a table as columns `{ id, head, align, truncate, priority, grow }` and rows
//! `{ id, cells: { columnId: text } }` (`TspTableProps` of `pi-wire/src/tsp.ts`, omp 18.13.0), and builds its `/hotkeys` sheet and its usage
//! report so. That is not the `label` and the lists of texts that a plugin's screen says, which `blocks` was first written for: a table read
//! only as those had no heads and one empty cell for each row. The shapes below are written from omp's source and fed through the wire as omp
//! sends them (omp is never run here).

use super::blocks::{self, Align, Cell, Table};
use super::omp_fixtures::*;
use super::*;

/// A surface that holds `node` in its main region, and the table that a window reads from it.
fn table_of(node: Value) -> Table {
    let mut tsp = Tsp::new(SIZE, true);
    open_regions(&mut tsp);
    add_to(&mut tsp, "main", node, 2);
    let surface = tsp.doc.live().expect("a surface is open");
    Table::of(&surface.nodes["t"], &|row| blocks::row_cells(surface, row))
}

fn words(text: &str) -> Cell {
    Cell::Text(text.to_string())
}

/// The sheet that `/hotkeys` opens: a table for each group, the key cells carry `key` spans and the second column grows.
fn hotkeys() -> Value {
    json!({ "id": "t", "k": "table", "p": {
        "role": "omp.hotkeys.table",
        "cols": [{ "id": "keys", "head": "Key" }, { "id": "action", "head": "Action", "grow": 1 }],
        "rows": [
            { "id": "0", "cells": { "keys": [{ "t": "Ctrl+", "s": "key" }, { "t": "K", "s": "key" }], "action": "Open the palette" } },
            { "id": "1", "cells": { "action": [{ "t": "Close", "s": "strong" }], "keys": "Esc" } },
            { "id": "2", "cells": { "keys": "Tab" } },
        ] } })
}

#[test]
fn an_omp_table_has_the_heads_it_names_and_a_cell_for_each_column_of_a_row() {
    let table = table_of(hotkeys());
    assert_eq!(table.cols.iter().map(|col| col.label.as_str()).collect::<Vec<_>>(), ["Key", "Action"]);
    assert!(table.has_head(), "omp names its heads with `head`");
    assert_eq!(
        table.rows,
        [
            [words("Ctrl+K"), words("Open the palette")],
            // The order of the cells in a row is the program's own; the order of the columns is the table's.
            [words("Esc"), words("Close")],
            // A column that the row says nothing for is an empty cell, so that the cells after it keep their columns.
            [words("Tab"), words("")],
        ]
    );
    assert_eq!(table.cut, 0);
}

#[test]
fn an_omp_column_says_how_its_cells_are_set_and_a_row_is_found_by_the_id_of_its_column() {
    // The usage report's table: a day column, then numbers set at the end. The cells are not in the order of the columns, and one names
    // a column that the table does not have.
    let table = table_of(json!({ "id": "t", "k": "table", "p": {
        "cols": [{ "id": "day", "priority": 3 }, { "id": "tokens", "head": "Tokens", "align": "end" }, { "id": "cost", "head": [{ "t": "Cost", "s": "muted" }], "align": "end" }],
        "rows": [{ "id": "mon", "cells": { "cost": "$1.20", "gone": "never shown", "tokens": "12,000", "day": "Mon" } }],
    } }));
    assert_eq!(table.cols.iter().map(|col| col.align).collect::<Vec<_>>(), [Align::Start, Align::End, Align::End]);
    assert_eq!(table.cols.iter().map(|col| col.label.as_str()).collect::<Vec<_>>(), ["", "Tokens", "Cost"], "a head is text or spans, and a column may have none");
    assert_eq!(table.rows, [[words("Mon"), words("12,000"), words("$1.20")]]);
}

#[test]
fn a_plugins_table_is_read_as_it_was() {
    // The shape of a plugin's screen is not touched by the reading of omp's: `label`, lists of texts, a row that is not a list.
    let table = table_of(json!({ "id": "t", "k": "table", "p": {
        "cols": ["PR", { "label": "Lines", "align": "end" }],
        "rows": [["#12", "+3"], "alone"],
    } }));
    assert_eq!(table.cols.iter().map(|col| col.label.as_str()).collect::<Vec<_>>(), ["PR", "Lines"]);
    assert_eq!(table.rows, vec![vec![words("#12"), words("+3")], vec![words("alone")]]);
}

#[test]
fn an_omp_table_is_written_as_text_with_its_heads_and_its_rows_for_a_terminal_that_only_has_text() {
    let mut tsp = Tsp::new(SIZE, true);
    open_regions(&mut tsp);
    add_to(&mut tsp, "main", hotkeys(), 2);
    let out = String::from_utf8(tsp.paint()).unwrap();
    for wanted in ["Key", "Action", "Ctrl+K", "Open the palette", "Esc", "Close", "Tab"] {
        assert!(out.contains(wanted), "{wanted:?} is not in {out:?}");
    }
}
