//! The row of Settings that each setting of the general file is told on: where a line of `@changed` goes to (`search_filters.rs`).
//!
//! The strip of changes reads a key's letters as the name of a row (`changed::row_title_of`). That finds the row of a setting whose name is its row's (`ligatures`) and none for one whose name is
//! not (`show_status_bar` is the row `Status bar`, `notifications.bell` is `Bell banner`), and a list that goes to a row cannot guess. The table is `rows_of_keys.tsv`, and a test holds it to
//! the settings that a list may hold (`changes::GENERAL`) and to the rows of the table of doors, so a setting that is added without a line, or a row that is renamed, is told by name.

use std::sync::OnceLock;

/// What the table says of a setting.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Told {
    /// The row that tells it, by its title in English.
    On(&'static str),
    /// No row of a page writes it: a menu of the window does, or the page of one agent.
    Nowhere,
}

/// The lines of the table: the setting as the file names it (`table.key`, the key alone at the top of the file) and the title of its row, or a dash.
pub(super) fn lines() -> &'static [(&'static str, &'static str)] {
    static ALL: OnceLock<Vec<(&'static str, &'static str)>> = OnceLock::new();
    ALL.get_or_init(|| include_str!("rows_of_keys.tsv").lines().filter(|line| !line.is_empty() && !line.starts_with('#')).filter_map(|line| line.split_once('\t')).collect())
}

/// What the table says of `key` in `table` (empty for a key at the top of the file): none for a setting that has no line.
pub(super) fn told(table: &str, key: &str) -> Option<Told> {
    let (_, title) = lines().iter().find(|(id, _)| is(id, table, key))?;
    Some(if *title == "-" { Told::Nowhere } else { Told::On(*title) })
}

/// Whether a line's first cell names this setting.
fn is(id: &str, table: &str, key: &str) -> bool {
    if table.is_empty() {
        return id == key;
    }
    id.strip_prefix(table).and_then(|rest| rest.strip_prefix('.')) == Some(key)
}
