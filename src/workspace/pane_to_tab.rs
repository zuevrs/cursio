//! A pane moved to another tab by words (b5118; Rex Beta's `Move Pane to Tab...`). ONE page of the other tabs of the window is the way to pick the tab by its name: the palette's `Move pane to tab...` opens it for the
//! pane that has the keyboard, and a name typed in it that none of the tabs has stands last as a row of its own that takes the pane out of its tab into a new tab of that name (`palette/typed_rows.rs`).
//! What lands is what the line `Move to...` of a pane's menu and a drop on a tab do (`move_pane_to_tab`, `break_pane_out`): the pane keeps running and the server is told nothing.
//!
//! What is arithmetic stands at the top, with its own tests; the window's part is `impl Workspace` under it.

use super::move_pane::{CLOSES_TAB, numbered};
use super::*;

/// How long a name may be in the field's own words, `Move NAME to a tab`, before it is cut.
const NAME_IN_WORDS: usize = 28;

/// What the quiet line of a tab's row says: how many panes the tab has and, when the pane that moves is all its own tab has, that the move ends that tab as well (the menu's line says `closes tab` at its end).
pub(super) fn target_detail(panes: usize, closes_tab: bool) -> String {
    let count = tr_n!(panes, "{n} pane", "{n} panes");
    if closes_tab { format!("{count} \u{b7} {}", tr!(CLOSES_TAB)) } else { count }
}

/// What the field of the page says while it is empty: the pane that moves, named.
pub(super) fn field_words(name: &str) -> String {
    let shown = crate::graphemes::head(name, NAME_IN_WORDS);
    let name = if shown.len() < name.len() { format!("{shown}\u{2026}") } else { name.to_string() };
    tr_f!("Move {pane} to a tab", pane = name)
}

impl Workspace {
    /// Whether the pane `id` is all that its tab has, the floats counted: the move of it takes its tab away.
    pub(super) fn pane_is_alone(&self, id: PaneId) -> bool {
        self.tab_of_pane(id).is_some_and(|from| self.float.panes(&self.tabs[from]).len() == 1)
    }

    /// The tabs that the pane `id` could go to, each with how many panes it has: every other tab of the window, in the order of the row, named as the list names them (a name that more than one tab has is numbered,
    /// as in the menu of the pane). A window is one computer's, so every tab it has is a tab that the pane can go to.
    pub(super) fn pane_move_targets(&self, id: PaneId, cx: &gpui_kit::App) -> Vec<(u64, String, usize)> {
        let Some(from) = self.tab_of_pane(id) else {
            return Vec::new();
        };
        let others: Vec<usize> = (0..self.tabs.len()).filter(|ix| *ix != from).collect();
        let names: Vec<String> = others.iter().map(|ix| self.tab_label(*ix, cx).0).collect();
        others.into_iter().zip(numbered(&names)).map(|(ix, name)| (self.tabs[ix].id, name, self.float.panes(&self.tabs[ix]).len())).collect()
    }

    /// Whether the pane `id` can be moved by words: there is another tab to put it in, or its tab has other panes, so that a tab can be made for it.
    pub(super) fn can_move_pane_by_words(&self, id: PaneId) -> bool {
        self.tab_of_pane(id).is_some_and(|from| self.tabs.len() > 1 || self.float.panes(&self.tabs[from]).len() > 1)
    }

    /// What the page says while it has no row to show: the window has no other tab, and the name typed makes one.
    fn no_other_tab() -> String {
        tr!("No other tab in this window: type a name to make one for the pane").to_string()
    }

    /// Opens the page of the tabs that the pane `id` could go to, in a palette of its own as the other lists are opened (one that is open is put away first). A pick moves the pane, and a name typed that no tab has makes a
    /// tab of that name for it (`move_pane_to_new_tab`), where the pane has company in its tab: the only pane of a tab is in a tab of its own already.
    pub(super) fn open_move_pane_to(&mut self, id: PaneId, window: &mut Window, cx: &mut Context<Self>) {
        if self.palette.is_some() {
            self.close_palette(window, cx);
        }
        let alone = self.pane_is_alone(id);
        let entries: Vec<Entry> =
            self.pane_move_targets(id, cx).into_iter().map(|(tab, name, panes)| Entry::move_pane_to(id, tab, &name, target_detail(panes, alone))).collect();
        let words = field_words(&self.pane_name(id, cx));
        let theme = self.theme;
        let palette = cx.new(|cx| {
            let mut page = Palette::move_pane_to_tab(entries, Self::no_other_tab(), id, !alone, theme, window, cx);
            page.say_placeholder(words, window, cx);
            page
        });
        self.show_palette(palette, window, cx);
    }

    /// `Move pane to tab...`: the page, for the pane that has the keyboard. A key that a person gave it works where the palette would not list it, and says why nothing opens.
    pub(super) fn open_move_front_pane_to_tab(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(pane) = self.tabs.get(self.active).map(|tab| tab.focused) else {
            return;
        };
        if !self.can_move_pane_by_words(pane) {
            self.say_here(tr!("No other tab in this window to move the pane to").to_string(), true, cx);
            return;
        }
        self.open_move_pane_to(pane, window, cx);
    }

    /// A tab of the page was picked: the pane goes into it and stands beside the pane that has the keyboard there, as a drop on the tab does. The pane that is all its tab has takes that tab with it: choosing the row is
    /// the asking for it, as it is for the line of the menu. A pane or a tab that is gone since the page was opened moves nothing, and so does a pane that is in that tab already.
    pub(super) fn move_pane_picked(&mut self, pane: PaneId, tab: u64, window: &mut Window, cx: &mut Context<Self>) {
        let (Some(from), Some(to)) = (self.tab_of_pane(pane), self.tabs.iter().position(|other| other.id == tab)) else {
            return;
        };
        if from == to {
            return;
        }
        let ends_tab = self.pane_is_alone(pane);
        self.move_pane_to_tab(pane, tab, ends_tab, window, cx);
    }

    /// The name typed was no tab's: the pane is taken out of its tab into a tab of its own, which stands after the one it left and is named by what was typed (cleaned as a tab's own rename cleans it). A pane that is all
    /// its tab has is in a tab of its own already, so nothing moves and nothing is renamed.
    pub(super) fn move_pane_to_new_tab(&mut self, pane: PaneId, name: &str, window: &mut Window, cx: &mut Context<Self>) {
        if self.tab_of_pane(pane).is_none() || self.pane_is_alone(pane) {
            return;
        }
        let before = self.tabs.len();
        self.break_pane_out(pane, window, cx);
        // The tab that the pane made is the one in front, with the pane in it; where nothing was made there is nothing to name.
        if self.tabs.len() == before + 1
            && let Some(made) = self.tabs.get_mut(self.active)
            && made.focused == pane
        {
            made.name = tabs::clean_name(name);
            self.touch(cx);
            cx.notify();
        }
    }
}
