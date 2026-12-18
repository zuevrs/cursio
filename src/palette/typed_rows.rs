//! The row that the words typed in a page make, for a page whose answer may be a name that none of its rows has (b5118): `Move pane to tab...` lists the other tabs of the window, and a name typed in it ends the
//! list as a row of its own, `New tab "name"`, which takes the pane out of its tab into a new tab of that name (`workspace/pane_to_tab.rs`).
//!
//! It is the plugin list's `Use "..."` row done for a list of ours: the row is made again from the words at every key (`Palette::typed_rows`, called where the rows are made), stands after the rows that matched, and is
//! lit when nothing else matched, so that Return on a name that no tab has makes the tab. What the name is cleaned to is the one rule that a tab's own rename has (`tab_names::clean_name`), so the row says the
//! name that the tab will have.

use super::*;

/// What the page of `Move pane to tab...` keeps besides its rows.
#[derive(Clone, Copy, Debug)]
pub(super) struct PaneToTab {
    /// The pane that is moved: the one that had the keyboard when the page was opened.
    pane: u32,
    /// A name typed may make a new tab for it. A pane that is all its tab has is in a tab of its own already, so for it no row is made.
    may_make: bool,
}

/// How long the name in the row may be before it is cut for the row (the tab keeps the whole of what `clean_name` leaves).
const SHOWN: usize = 40;

/// The name as the row says it: the whole of it, or its start between whole clusters with an ellipsis where it was cut.
fn shown(name: &str) -> String {
    let start = crate::graphemes::head(name, SHOWN);
    if start.len() < name.len() { format!("{}\u{2026}", start.trim_end()) } else { name.to_string() }
}

/// The row that makes a tab of the typed name for `pane`: none while nothing is typed, or when what is typed is nothing once it is cleaned as a tab's name is.
pub(super) fn new_tab_row(pane: u32, typed: &str) -> Option<Entry> {
    let name = crate::tab_names::clean_name(typed)?;
    let title = tr_f!("New tab \u{201c}{name}\u{201d}", name = shown(&name));
    Some(Entry {
        choice: Choice::MovePaneToNewTab { pane, name },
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
    /// The page of the other tabs of the window, in the order of the row, to pick the one that the pane `pane` is moved to (`Move pane to tab...`). `nothing` is what is said while there is no tab to list. With `may_make` a name
    /// typed that no tab has stands last as a row that makes a tab of that name.
    pub fn move_pane_to_tab(entries: Vec<Entry>, nothing: String, pane: u32, may_make: bool, theme: Theme, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let mut palette = Self::build(entries, tr!("Move pane to a tab"), None, Some(nothing), theme, window, cx);
        palette.pane_to_tab = Some(PaneToTab { pane, may_make });
        palette
    }

    /// The row that the typed words make, after the rows that matched: called where the rows are made from the entries.
    pub(super) fn typed_rows(&mut self, query: &str) {
        if self.layouts.is_some() {
            self.layout_typed_rows(query);
            return;
        }
        let Some(page) = self.pane_to_tab.filter(|page| page.may_make) else {
            return;
        };
        if let Some(entry) = new_tab_row(page.pane, query) {
            self.rows.push(Row::plain(entry));
        }
    }
}
