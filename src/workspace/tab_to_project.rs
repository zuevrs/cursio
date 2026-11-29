//! Moving a tab to another project without a drag (b4266; Rex Beta's `Move Tab to Session...`, `Move Tab to Previous Session` and `Move Tab to Next Session`). ONE page of the window's projects is
//! the way to pick a project by words: the palette's `Move tab to project...` opens it for the tab in front and the line `Move to project...` of a tab's menu (the list's and the strip's, and the
//! menu of the tabs that are chosen) opens it for the tab that was pressed. The two commands that go to the project before or after the tab's own take no page. What lands is what a drop on the
//! project's heading does (`Workspace::move_tab_to_project`, `tabs::join_project`), for the tab and the tabs chosen with it.
//!
//! What is arithmetic stands at the top, with its own tests (`beside`); the window's part is `impl Workspace` under it.

use super::*;
use crate::sidebar as model;

/// Which way along the headings of the list `Move tab to previous project` and `Move tab to next project` go.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Beside {
    Before,
    After,
}

/// The project beside `from` among `order` (the projects as the headings of the list stand, top to bottom), the one before it or the one after it. A tab that is in no project stands after the
/// last one, so it has the last project before it and nothing after it. The ends are ends: there is no going round, and a project that `order` does not hold has no neighbour.
pub(super) fn beside<'a>(order: &'a [PathBuf], from: Option<&Path>, way: Beside) -> Option<&'a PathBuf> {
    let at = match from {
        Some(root) => order.iter().position(|each| each == root)?,
        None => order.len(),
    };
    match way {
        Beside::Before => order.get(at.checked_sub(1)?),
        Beside::After => order.get(at + 1),
    }
}

impl Workspace {
    /// The projects that the tabs of this window are in, in the order that the headings of the list stand in (the person's order of them, `project_order`), each with how many tabs are under it. The
    /// pinned tabs, the tabs of no project and the tabs that the person put in a section of their own are in none of them: the list shows them elsewhere.
    pub(super) fn tab_projects(&self, cx: &gpui_kit::App) -> Vec<(PathBuf, usize)> {
        let rows = self.sidebar_rows(cx);
        let sections = self.order_projects(&rows, model::sections(&rows, false, &[]));
        sections
            .iter()
            .filter(|section| section.machine == self.machine)
            .flat_map(|section| section.groups.iter())
            .filter(|group| !group.pinned && group.section.is_none())
            .filter_map(|group| Some((group.project.clone()?, group.rows.len() + group.hidden)))
            .collect()
    }

    /// The projects that the tab `tab`, with the tabs chosen with it, could go to: each project of the list but the one they are all in already, in the order of the headings.
    pub(super) fn move_targets(&self, tab: u64, cx: &gpui_kit::App) -> Vec<(PathBuf, usize)> {
        self.tab_projects(cx).into_iter().filter(|(root, _)| self.can_join_project(tab, root)).collect()
    }

    /// Whether the tab `tab` could go to some project of the window. It reads the groups of the tabs and builds no row of the list, so that the palette and the menu of a tab can ask it each
    /// time they are drawn: a project is one that an unpinned tab is grouped under, as the list has a heading for it.
    pub(super) fn can_move_to_a_project(&self, tab: u64) -> bool {
        let mut seen: Vec<&Path> = Vec::new();
        for root in self.tabs.iter().filter(|other| !other.pinned && self.list.section_of(other.id).is_none()).filter_map(|other| self.tab_group(other)) {
            if !seen.contains(&root) {
                seen.push(root);
                if self.can_join_project(tab, root) {
                    return true;
                }
            }
        }
        false
    }

    /// The project that stands before or after the one the tab `tab` is in, as the headings stand, when the tab (and the tabs chosen with it) could go there. A block of tabs that are in several
    /// projects goes by the project of the tab that was asked for.
    pub(super) fn neighbour_project(&self, tab: u64, way: Beside, cx: &gpui_kit::App) -> Option<PathBuf> {
        let own = self.tabs.iter().find(|other| other.id == tab).and_then(|other| self.tab_group(other));
        let order: Vec<PathBuf> = self.tab_projects(cx).into_iter().map(|(root, _)| root).collect();
        beside(&order, own, way).filter(|root| self.can_join_project(tab, root)).cloned()
    }

    /// What the page says when no project is left to go to.
    fn nowhere_to_move() -> String {
        tr!("No other project in this window to move the tab to").to_string()
    }

    /// The tab `id` named in a line that says what is done to it: its name as the list shows it, cut after 28 letters at the end of a whole cluster and marked with an ellipsis.
    pub(super) fn tab_named(&self, id: u64, cx: &gpui_kit::App) -> String {
        let title = self.tabs.iter().position(|tab| tab.id == id).map(|ix| self.tab_label(ix, cx).0).unwrap_or_default();
        let shown = crate::graphemes::head(&title, 28);
        if shown.len() < title.len() { format!("{shown}\u{2026}") } else { title }
    }

    /// What the field of the page says while it is empty: the tab it is for, named, or how many tabs go together. The page opens from the menu of any tab and the list lights the tab in front,
    /// which is often not the one, so the page must say it.
    pub(super) fn move_page_words(&self, tab: u64, cx: &gpui_kit::App) -> String {
        let carried = self.block_of(tab).len();
        if carried > 1 {
            tr_n!(carried, "Move {n} tab to a project", "Move {n} tabs to a project")
        } else {
            tr_f!("Move {tab} to a project", tab = self.tab_named(tab, cx))
        }
    }

    /// Opens the page of the projects that the tab `tab` could go to, in a palette of its own as the other lists are opened (one that is open is put away first). A pick moves the tab, and the
    /// tabs chosen with it, to that project (`move_tab_to_project`).
    pub(super) fn open_move_to_project(&mut self, tab: u64, window: &mut Window, cx: &mut Context<Self>) {
        if self.palette.is_some() {
            self.close_palette(window, cx);
        }
        let home = crate::procinfo::home();
        let entries: Vec<Entry> = self
            .move_targets(tab, cx)
            .iter()
            .map(|(root, tabs)| Entry::move_to_project(tab, root, &self.config.project_label(root), home.as_deref(), *tabs))
            .collect();
        let theme = self.theme;
        let words = self.move_page_words(tab, cx);
        let palette = cx.new(|cx| {
            let mut page = Palette::move_to_project(entries, Self::nowhere_to_move(), theme, window, cx);
            page.say_placeholder(words, window, cx);
            page
        });
        self.show_palette(palette, window, cx);
    }

    /// `Move tab to project...`: the page, for the tab in front. A key that a person gave it works where the palette would not list it, and says why nothing opens.
    pub(super) fn move_front_tab_to_project(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(front) = self.tabs.get(self.active).map(|tab| tab.id) else { return };
        if !self.can_move_to_a_project(front) {
            self.say_here(Self::nowhere_to_move(), true, cx);
            return;
        }
        self.open_move_to_project(front, window, cx);
    }

    /// `Move tab to previous project` and `Move tab to next project`: the tab in front, and the tabs chosen with it, go to the project beside their own and a line says which. At the end of the
    /// headings there is nothing beside, and the line says so.
    pub(super) fn move_front_tab_beside(&mut self, way: Beside, cx: &mut Context<Self>) {
        let Some(front) = self.tabs.get(self.active).map(|tab| tab.id) else { return };
        match self.neighbour_project(front, way, cx) {
            Some(root) => self.move_tab_to_project(front, &root, cx),
            None => {
                let said = match way {
                    Beside::Before => tr!("No project before this tab's project"),
                    Beside::After => tr!("No project after this tab's project"),
                };
                self.say_here(said.to_string(), true, cx);
            }
        }
    }
}
