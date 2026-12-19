//! Two panes of different tabs shown side by side for a while: `Compare with...` lists the panes of the other tabs, and a pick brings that pane and the one that has the keyboard into a tab of their own that
//! stands after the first one's tab. They are the same panes (the program in each runs on, the draft in each stays, each is on the screen once and no session is made twice): only the tabs change, as they do
//! when a pane is moved to another tab. What is kept of the places the panes came from (`compare.rs`, tested without a window) lets the end put them back: the tab and its shape, its place in the row, where the pane
//! stood beside its neighbour, and who had the keyboard. What a person did meanwhile is never undone. The comparison ends by its row on the same page, by `Compare with...` again for another pair, by closing
//! its tab (the panes go home; nothing is closed), by a layout being put back, and by the window being saved, which writes the tabs as the end would leave them.

use super::*;
use crate::compare as pair;
use crate::named_layouts::MadeFloat;

impl Workspace {
    /// The comparison that is going on, if its tab is still there: a tab that was torn out into a window of its own, or that its last pane closing ended, took the comparison with it.
    pub(super) fn compare_on(&self) -> Option<&pair::Compare> {
        self.layouts.compare.as_ref().filter(|compare| self.tabs.iter().any(|tab| tab.id == compare.tab))
    }

    /// Whether the tab at `ix` is the one that holds the comparison.
    pub(super) fn is_compare_tab(&self, ix: usize) -> bool {
        self.compare_on().is_some_and(|compare| self.tabs.get(ix).is_some_and(|tab| tab.id == compare.tab))
    }

    /// The tabs of the row as the comparison sees them.
    fn compare_rows(&self) -> Vec<pair::Row> {
        self.tabs
            .iter()
            .map(|tab| pair::Row { id: tab.id, root: tab.root.clone(), focused: tab.focused, name: tab.name.clone(), kept_with: tab.kept_with.clone(), pinned: tab.pinned, zoomed: tab.zoomed })
            .collect()
    }

    /// A tab as the comparison holds it, back as the window's.
    fn tab_of_row(row: pair::Row) -> Tab {
        Tab { id: row.id, root: row.root, focused: row.focused, name: row.name, kept_with: row.kept_with, pinned: row.pinned, zoomed: row.zoomed }
    }

    /// The tabs that a comparison took out of the row, because a pane was all of them, and that its end makes again with the number they had: each with that pane. What the window keeps of a tab
    /// (muted, its section, when it was first seen, its side panel) is kept for such a tab while it is away, as it is for the tabs of the row.
    pub(super) fn tabs_away(&self) -> Vec<(u64, PaneId)> {
        self.compare_on().map_or_else(Vec::new, |compare| compare.origins.iter().filter(|origin| origin.ended).map(|origin| (origin.tab.id, origin.pane)).collect())
    }

    /// The tabs as they are saved: the tabs of the window, except while a comparison is on, when they are what its end would leave, so that a window that is closed or cut short in the middle of one comes back
    /// with every pane in the tab it came from (`state`), and the panes that floated over those tabs floating again. A pane that floats over the comparison's tab is saved where the end would put it (the end docks it first).
    pub(super) fn tabs_saved(&self, cx: &gpui_kit::App) -> (Vec<TabState>, usize) {
        let Some(compare) = self.compare_on() else {
            return (self.tabs.iter().map(|tab| self.tab_saved(tab, cx)).collect(), self.active);
        };
        let mut rows = self.compare_rows();
        if let Some(row) = rows.iter_mut().find(|row| row.id == compare.tab) {
            for over in self.float.of(compare.tab) {
                let beside = *row.root.leaves().last().expect("a tab has a pane");
                row.root = row.root.clone().insert_leaf(beside, over.pane, Direction::Right, 0.5);
            }
        }
        let (mut active, mut next) = (self.active, self.next_tab);
        pair::end(&mut rows, &mut active, &mut next, compare);
        let docked: Vec<Tab> = rows.iter().cloned().map(Self::tab_of_row).collect();
        let floating = pair::float_again(&mut rows, compare);
        let at = active.min(rows.len().saturating_sub(1));
        let cwd_of = |id: PaneId| -> Option<String> { self.panes.get(&id)?.terminal.read(cx).cwd.as_ref().map(|dir| dir.to_string_lossy().into_owned()) };
        let tabs = rows
            .into_iter()
            .map(Self::tab_of_row)
            .zip(&docked)
            .map(|(tab, whole)| {
                let mut saved = self.tab_saved(&tab, cx);
                if tab.id == compare.tab {
                    // The floats over it were docked above, with the rest of its panes.
                    saved.floats.clear();
                }
                let again: Vec<&MadeFloat> = floating.iter().filter(|(over, _)| *over == tab.id).map(|(_, made)| made).collect();
                if !again.is_empty() {
                    // What hangs on a pane is saved whether the pane floats or is in the tree: it is read from the tab with the panes that float over it docked.
                    let every = self.tab_saved(whole, cx);
                    (saved.marks, saved.managers, saved.agents) = (every.marks, every.managers, every.agents);
                    saved.floats.extend(again.into_iter().map(|made| float::to_state(&float::from_state(&made.frame, made.pane, &Some), cwd_of(made.pane))));
                }
                saved
            })
            .collect();
        (tabs, at)
    }

    /// The tabs of `rows` are the tabs of the window, in that order, with `active` in front. `gone` are the tabs that ended for good (the ones that were not made again): what hangs on them goes. The panes in
    /// `floating` float over the tab with the number they come with, as they stood (`compare::float_again` took them out of its arrangement).
    fn put_rows(&mut self, rows: Vec<pair::Row>, active: usize, gone: &[u64], floating: Vec<(u64, MadeFloat)>, window: &mut Window, cx: &mut Context<Self>) {
        for id in gone {
            self.goto.forget_tab(*id);
            self.float.forget_tab(*id);
        }
        self.tabs = rows.into_iter().map(Self::tab_of_row).collect();
        for (tab, made) in floating {
            self.float.add(tab, float::from_state(&made.frame, made.pane, &Some));
        }
        self.active = active.min(self.tabs.len().saturating_sub(1));
        self.forget_gone_chosen();
        self.scroll_to_tab(self.active);
        self.after_move(window, cx);
    }

    /// The pane of the tab at `ix` that a comparison shows: the tiled pane that has the keyboard, or the one that a float over it has it from.
    fn compare_pane_of(&self, ix: usize) -> Option<PaneId> {
        self.tabs.get(ix).map(|tab| self.float.lead(tab))
    }

    /// The pane `first` is shown beside the pane `second`, which are in tabs of their own. A comparison that is on is put back first. Where the floats of the two tabs cannot be docked, or the two are in one
    /// tab, nothing is moved and the line at the foot says so.
    pub(super) fn begin_compare(&mut self, first: PaneId, second: PaneId, window: &mut Window, cx: &mut Context<Self>) {
        self.end_compare(window, cx);
        self.layouts.compare = None;
        let (Some(a), Some(b)) = (self.tab_of_pane(first), self.tab_of_pane(second)) else {
            return;
        };
        if a == b {
            self.say_here(tr!("These two are in one tab already").to_string(), true, cx);
            return;
        }
        // The floats of the two tabs are docked so that the panes can be taken out of the arrangements; how each stood is kept, and each floats again when the panes are home.
        let floated: Vec<pair::Floated> = [a, b]
            .into_iter()
            .filter_map(|ix| self.tabs.get(ix))
            .map(|tab| pair::Floated { tab: tab.id, frames: self.float.of(tab.id).iter().map(|float| float::to_state(float, None)).collect(), zoomed: self.zoom_to_save(tab) })
            .filter(|was| !was.frames.is_empty())
            .collect();
        for ix in [a, b] {
            if !self.dock_all_floats(ix) {
                self.say_here(tr!("A floating pane could not be put in its tab, so nothing was moved").to_string(), true, cx);
                return;
            }
        }
        let mut rows = self.compare_rows();
        let (mut active, mut next) = (self.active, self.next_tab);
        let Ok(mut compare) = pair::begin(&mut rows, &mut active, &mut next, first, second) else {
            self.say_here(tr!("These two are in one tab already").to_string(), true, cx);
            return;
        };
        let name = tr!("Comparison").to_string();
        if let Some(row) = rows.iter_mut().find(|row| row.id == compare.tab) {
            row.name = Some(name.clone());
        }
        compare.named = Some(name);
        compare.floated = floated;
        self.next_tab = next;
        // It is on before the row is put, so that what the window keeps of a tab that a pane was all of is not let go of while that tab is away (`tabs_away`).
        self.layouts.compare = Some(compare);
        self.put_rows(rows, active, &[], Vec::new(), window, cx);
    }

    /// The two panes go back to the tabs they came from, as they stood and where the tabs are now (`compare::end`). False where no comparison was on. The tab that held them ends, with nothing closed, unless
    /// a hand put something else in it.
    pub(super) fn end_compare(&mut self, window: &mut Window, cx: &mut Context<Self>) -> bool {
        let Some(compare) = self.layouts.compare.take() else {
            return false;
        };
        let Some(here) = self.tabs.iter().position(|tab| tab.id == compare.tab) else {
            return false;
        };
        self.dock_all_floats(here);
        let mut rows = self.compare_rows();
        let (mut active, mut next) = (self.active, self.next_tab);
        let left = pair::end(&mut rows, &mut active, &mut next, &compare);
        let floating = pair::float_again(&mut rows, &compare);
        self.next_tab = next;
        let gone: Vec<u64> = if left.stays { Vec::new() } else { vec![compare.tab] };
        self.put_rows(rows, active, &gone, floating, window, cx);
        true
    }

    /// The rows of the page of `Compare with...` for the pane `first`: the row that puts back a comparison that is on, and then every pane of every other tab, a tab that is all one pane by its own name. A
    /// pane is named as the strip names its tab, or by its own name where the tab has more of them, and quietly by its project.
    fn compare_entries(&self, first: PaneId, cx: &gpui_kit::App) -> Vec<Entry> {
        let mut entries = Vec::new();
        if self.compare_on().is_some() {
            entries.push(Entry::compare(pair::Pick::End, tr!("Put the two panes back"), None));
        }
        let from = self.tab_of_pane(first);
        let on = self.compare_on().map(|compare| compare.tab);
        let names = self.other_tab_names(from.unwrap_or(usize::MAX), str::to_string, cx);
        for (ix, tab_name) in names {
            let tab = &self.tabs[ix];
            if Some(tab.id) == on {
                continue;
            }
            let panes = self.float.panes(tab);
            let project = self.tab_group(tab).and_then(|root| root.file_name()).map(|name| name.to_string_lossy().into_owned());
            for pane in panes.iter().copied() {
                let (title, kind) = if panes.len() == 1 { (tab_name.clone(), None) } else { (self.pane_name(pane, cx), Some(tab_name.clone())) };
                let detail: Vec<String> = kind.into_iter().chain(project.clone()).filter(|part| *part != title).collect();
                let detail = (!detail.is_empty()).then(|| detail.join(" \u{b7} "));
                entries.push(Entry::compare(pair::Pick::Begin { first, second: pane }, &title, detail));
            }
        }
        entries
    }

    /// Opens the page of the panes that the pane `first` could be shown beside, in a palette of its own as the other lists are opened (one that is open is put away first).
    pub(super) fn open_compare_with(&mut self, first: PaneId, window: &mut Window, cx: &mut Context<Self>) {
        if self.palette.is_some() {
            self.close_palette(window, cx);
        }
        let entries = self.compare_entries(first, cx);
        let words = tr_f!("Compare {pane} with\u{2026}", pane = self.pane_name(first, cx));
        let theme = self.theme;
        let palette = cx.new(|cx| {
            let mut page = Palette::compare_with(entries, tr!("No other tab to compare with").to_string(), theme, window, cx);
            page.say_placeholder(words, window, cx);
            page
        });
        self.show_palette(palette, window, cx);
    }

    /// `Compare with...`: the page for the pane that has the keyboard in the tab in front.
    pub(super) fn open_compare_front(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(first) = self.compare_pane_of(self.active) else {
            return;
        };
        self.open_compare_with(first, window, cx);
    }

    /// The line `Compare with...` of a tab's menu: the page for the pane that names the tab.
    pub(super) fn open_compare_for_tab(&mut self, tab: u64, window: &mut Window, cx: &mut Context<Self>) {
        let Some(first) = self.tabs.iter().position(|other| other.id == tab).and_then(|ix| self.compare_pane_of(ix)) else {
            return;
        };
        self.open_compare_with(first, window, cx);
    }

    /// Whether the line `Compare with...` is in the menu of the tab at `ix`: there is another tab to show a pane of beside it.
    pub(super) fn can_compare(&self, ix: usize) -> bool {
        self.tabs.len() > 1 && self.tabs.get(ix).is_some()
    }

    /// A row of the page was picked.
    pub(super) fn compare_picked(&mut self, pick: pair::Pick, window: &mut Window, cx: &mut Context<Self>) {
        match pick {
            pair::Pick::Begin { first, second } => self.begin_compare(first, second, window, cx),
            pair::Pick::End => {
                self.end_compare(window, cx);
            }
        }
    }
}
