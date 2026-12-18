//! The pages of the layouts of a project (`Layouts...`, `Delete layout...`, `workspace/layouts.rs`) and of the panes of the other tabs that one may be shown beside (`Compare with...`, `workspace/compare.rs`).
//!
//! The first is a list that ends in a row of its own for a name typed that no layout has: `Save layout "name"`, or `Replace layout "name"` where a layout of that name is on the page. It is the row that
//! `New tab "name"` is in the list of `Move pane to tab...` (`typed_rows.rs`), made again from the words at every key, standing after the rows that matched, and lit when nothing else matched. What the
//! name is cleaned to is the one rule that a layout has (`named_layouts::tidy_name`), so the row says the name that the layout will have.

use super::*;
use crate::named_layouts::Pick;

/// What a page of layouts or of panes keeps besides its rows.
#[derive(Clone, Copy, Debug)]
pub(super) struct Page {
    /// What a script's `describe` calls the page.
    pub(super) kind: &'static str,
    /// A name typed may keep the tabs under it: the page of `Layouts...`, and not the page that takes one away or the page of panes.
    saves: bool,
}

/// How long the name in the row may be before it is cut for the row (the layout keeps the whole of what `tidy_name` leaves).
const SHOWN: usize = 40;

/// The name as the row says it: the whole of it, or its start between whole clusters with an ellipsis where it was cut.
fn shown(name: &str) -> String {
    let start = crate::graphemes::head(name, SHOWN);
    if start.len() < name.len() { format!("{}\u{2026}", start.trim_end()) } else { name.to_string() }
}

/// The row that keeps the tabs under the typed name: none while nothing is typed, or when what is typed is nothing once it is tidied. It replaces where `taken` (the names on the page) has that name.
pub(super) fn save_row(typed: &str, taken: &[&str]) -> Option<Entry> {
    let name = crate::named_layouts::tidy_name(typed)?;
    let replaces = taken.iter().any(|other| crate::named_layouts::same_name(other, &name));
    let title = if replaces {
        tr_f!("Replace layout \u{201c}{name}\u{201d}", name = shown(&name))
    } else {
        tr_f!("Save layout \u{201c}{name}\u{201d}", name = shown(&name))
    };
    Some(Entry {
        choice: Choice::Layout(Pick::Save(name)),
        title,
        detail: None,
        keywords: String::new(),
        urgent: false,
        tint: None,
        show: Show::Nothing,
        copy: None,
        logo: None,
    })
}

impl Palette {
    /// The page of the layouts of a project, in the order they were made, with the row that goes back last: a pick puts that layout back. `nothing` is what is said while there is no row to show. A name typed ends the list as a
    /// row that keeps the tabs under it (`save_row`).
    pub fn layouts(entries: Vec<Entry>, nothing: String, theme: Theme, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let mut palette = Self::build(entries, tr!("Pick a layout, or type a name to keep these tabs"), None, Some(nothing), theme, window, cx);
        palette.layouts = Some(Page { kind: "layouts", saves: true });
        palette
    }

    /// The page of the same layouts to take one away: no row is made of a typed name.
    pub fn layouts_to_delete(entries: Vec<Entry>, nothing: String, theme: Theme, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let mut palette = Self::build(entries, tr!("Pick a layout to delete"), None, Some(nothing), theme, window, cx);
        palette.layouts = Some(Page { kind: "layouts to delete", saves: false });
        palette
    }

    /// The page of the panes of the other tabs, to show one of them beside the pane that was named when the page was made; while two are compared, its first row puts them back.
    pub fn compare_with(entries: Vec<Entry>, nothing: String, theme: Theme, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let mut palette = Self::build(entries, tr!("Pick a pane to compare with"), None, Some(nothing), theme, window, cx);
        palette.layouts = Some(Page { kind: "compare", saves: false });
        palette
    }

    /// The row that the typed words make, after the rows that matched: called where the rows are made from the entries.
    pub(super) fn layout_typed_rows(&mut self, query: &str) {
        if !self.layouts.is_some_and(|page| page.saves) {
            return;
        }
        let taken: Vec<&str> = self
            .entries
            .iter()
            .filter_map(|entry| match &entry.choice {
                Choice::Layout(Pick::Switch(name)) => Some(name.as_str()),
                _ => None,
            })
            .collect();
        if let Some(entry) = save_row(query, &taken) {
            self.rows.push(Row::plain(entry));
        }
    }
}
