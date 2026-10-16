use super::*;
use crate::config::ClosedTab;

/// A tab that was closed a moment ago, drawn on its way out: it is gone from the tabs at once, and this is only its
/// picture, narrowing and fading where it was while the tabs after it come to the gap.
pub(super) struct Leaving {
    /// The id of the tab it was: each closing is an animation of its own.
    pub serial: u64,
    pub since: Instant,
    /// What the tab said of itself as it was closed (its mark, its title, how it was).
    pub row: crate::sidebar::Row,
    /// How wide its chip was in the strip, and how high its row was in the sidebar.
    pub width: f32,
    pub height: f32,
    /// The tab that came after it in the row (the picture is drawn before that one's chip); none when it was the last.
    pub next: Option<u64>,
    /// In the sidebar: the group it was in (whether the pinned one, and the project), and the tab above it there.
    pub group: (bool, Option<PathBuf>),
    pub above: Option<u64>,
}

/// Whether closing a pane is the closing of a pinned tab, which asks: the tab is pinned and this is the pane that is left.
fn closing_asks(pinned: bool, panes: usize) -> bool {
    pinned && panes == 1
}

impl Workspace {
    pub(super) fn split(&mut self, axis: Axis, window: &mut Window, cx: &mut Context<Self>) {
        self.split_with(axis, None, window, cx);
    }

    /// Splits the focused pane; the new shell is handed `input` as soon as
    /// it is up, as if it had been typed.
    pub(super) fn split_with(
        &mut self,
        axis: Axis,
        input: Option<String>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(target) = self.tabs.get(self.active).map(|tab| tab.focused) else {
            return;
        };
        // A pane of tmux is split by tmux: the new pane comes with its layout.
        if input.is_none() && self.tmux_split(axis) {
            return;
        }
        let cwd = self.current_directory(cx);
        let new = self.spawn_pane(cwd, input, window, cx);
        let tab = &mut self.tabs[self.active];
        // A zoomed tab shows all its panes again when it is split, the new one among them.
        tab.zoomed = None;
        tab.root.split(target, new, axis);
        tab.focused = new;
        self.focus_current(window, cx);
        self.touch(cx);
        cx.notify();
    }

    /// A pane is asked to be closed, by the button in its header or by the key (not because its program ended: that is
    /// `close_pane_by_id`). The last pane of a pinned tab is the tab, so closing it asks as closing the tab does.
    pub(super) fn request_close_pane(&mut self, id: PaneId, repeated: bool, window: &mut Window, cx: &mut Context<Self>) {
        let ask = self.tabs.iter().position(|tab| tab.root.contains(id)).filter(|ix| {
            let tab = &self.tabs[*ix];
            closing_asks(tab.pinned, tab.root.leaves().len())
        });
        match ask {
            Some(ix) => self.request_close_tab_with(ix, repeated, window, cx),
            None if self.tmux_close_pane(id, repeated, cx) => {}
            None => self.close_pane_by_id(id, window, cx),
        }
    }

    pub(super) fn close_pane_by_id(&mut self, id: PaneId, window: &mut Window, cx: &mut Context<Self>) {
        let Some(ix) = self.tabs.iter().position(|tab| tab.root.contains(id)) else {
            return;
        };
        // A pane of tmux is closed by tmux.
        if self.tmux_close_pane(id, false, cx) {
            return;
        }
        let order = self.tabs[ix].root.leaves();
        let position = order.iter().position(|pane| *pane == id).unwrap_or(0);
        let root = std::mem::replace(&mut self.tabs[ix].root, Node::Leaf(id));
        match root.remove(id) {
            Some(rest) => {
                let tab = &mut self.tabs[ix];
                tab.root = rest;
                // The zoomed pane that is closed is not zoomed any more; another one that is closed leaves the zoom as it was.
                tab.zoomed = layout::keep_zoom(tab.zoomed, &tab.root);
                if tab.focused == id {
                    // The pane that was after it, else the one before.
                    let remaining = tab.root.leaves();
                    tab.focused = order
                        .iter()
                        .skip(position + 1)
                        .chain(order.iter().take(position).rev())
                        .copied()
                        .find(|pane| remaining.contains(pane))
                        .unwrap_or(remaining[0]);
                }
            }
            None => {
                self.note_closing(ix, cx);
                let removed = self.tabs.remove(ix);
                self.browser.open_tabs.remove(&removed.id);
                if self.tabs.is_empty() {
                    self.drop_pane(id, cx);
                    cx.emit(WorkspaceEvent::Emptied);
                    return;
                }
                if self.active > ix || self.active >= self.tabs.len() {
                    self.active = self.active.saturating_sub(1).min(self.tabs.len() - 1);
                }
            }
        }
        self.drop_pane(id, cx);
        self.focus_current(window, cx);
        self.touch(cx);
        cx.notify();
    }

    pub(super) fn close_tab_at(&mut self, ix: usize, window: &mut Window, cx: &mut Context<Self>) {
        if ix >= self.tabs.len() {
            return;
        }
        // A tab of tmux is a window of tmux's: it is closed by tmux, which says so.
        if self.tmux_close_tab(ix, false, cx) {
            return;
        }
        self.note_closing(ix, cx);
        let tab = self.tabs.remove(ix);
        self.browser.open_tabs.remove(&tab.id);
        for pane in tab.root.leaves() {
            self.drop_pane(pane, cx);
        }
        if self.tabs.is_empty() {
            cx.emit(WorkspaceEvent::Emptied);
            return;
        }
        if ix < self.active || self.active >= self.tabs.len() {
            self.active = self.active.saturating_sub(1).min(self.tabs.len() - 1);
        }
        self.focus_current(window, cx);
        self.touch(cx);
        cx.notify();
    }

    pub(super) fn select_tab_at(&mut self, ix: usize, window: &mut Window, cx: &mut Context<Self>) {
        if ix < self.tabs.len() && ix != self.active {
            // A tab that is folded away is gone to by unfolding its project.
            if let Some(root) = self.tab_root_at(ix) {
                self.folded.remove(&root);
            }
            self.active = ix;
            self.scroll_to_tab(ix);
            self.drag = None;
            self.focus_current(window, cx);
            self.touch(cx);
            cx.notify();
        }
    }

    pub(super) fn step_tab(&mut self, delta: isize, window: &mut Window, cx: &mut Context<Self>) {
        if self.tabs.is_empty() {
            return;
        }
        // With the tabs in the sidebar "next" is the row below: the list is by project, and has no tab folded away.
        if let Some(order) = self.listed_tabs(window, cx) {
            if let Some(ix) = crate::sidebar::step(&order, self.active, delta) {
                self.select_tab_at(ix, window, cx);
            }
            return;
        }
        // The tabs that are folded away are not stepped through: they are one chip, to click.
        let shown: Vec<bool> = (0..self.tabs.len()).map(|ix| !self.tab_folded(ix)).collect();
        let ix = tabs::step(&shown, self.active, delta);
        self.select_tab_at(ix, window, cx);
    }

    pub(super) fn step_pane(&mut self, delta: isize, window: &mut Window, cx: &mut Context<Self>) {
        let Some(tab) = self.tabs.get(self.active) else {
            return;
        };
        // The keyboard stays in the pane that is zoomed: the others are not there to step to.
        if tab.zoomed.is_some() {
            return;
        }
        let order = tab.root.leaves();
        let current = order.iter().position(|pane| *pane == tab.focused).unwrap_or(0) as isize;
        let next = (current + delta).rem_euclid(order.len() as isize) as usize;
        self.focus_pane(order[next], window, cx);
    }

    pub(super) fn move_focus(&mut self, direction: Direction, window: &mut Window, cx: &mut Context<Self>) {
        let Some(tab) = self.tabs.get(self.active) else {
            return;
        };
        if let Some(next) = layout::neighbour(&self.layout, tab.focused, direction) {
            self.focus_pane(next, window, cx);
        }
    }

    // ---- naming and moving tabs -------------------------------------------

    /// What a tab says: the name it was given, or else what runs in it and
    /// the folder it is in.
    pub(super) fn tab_label(&self, ix: usize, cx: &gpui_kit::App) -> (String, Option<String>) {
        let Some(tab) = self.tabs.get(ix) else {
            return Default::default();
        };
        let running = self
            .panes
            .get(&tab.focused)
            .map(|pane| {
                let terminal = pane.terminal.read(cx);
                // A pane that is switched keeps the name it had until the other form has drawn (`switch_cover`).
                let name = pane.held().map_or_else(|| terminal.heading(), |held| held.name.clone());
                let folder = terminal.folder().filter(|folder| *folder != name);
                (name, folder)
            })
            .unwrap_or_default();
        tabs::title_of(tab.name.as_deref(), running)
    }

    /// Puts a field where the tab's name is, with the name selected so that
    /// typing replaces it. Enter keeps what was typed, Escape does not, and
    /// so does clicking elsewhere; an empty name gives the tab back its
    /// automatic one.
    pub(super) fn start_rename(&mut self, ix: usize, window: &mut Window, cx: &mut Context<Self>) {
        let Some(tab) = self.tabs.get(ix) else {
            return;
        };
        let id = tab.id;
        if self.renaming.as_ref().is_some_and(|renaming| renaming.tab == id) {
            return;
        }
        // One at a time.
        self.finish_rename(true, false, window, cx);
        let current = self.tab_label(ix, cx).0;
        self.select_tab_at(ix, window, cx);

        let theme = self.theme;
        let field = cx.new(|cx| {
            let mut field = Field::new("Name this tab", theme, 12.5, window, cx);
            field.preset(&current, window, cx);
            field
        });
        field.update(cx, |field, cx| field.select_all(window, cx));
        let focus = field.read(cx).focus.clone();
        window.focus(&focus, cx);
        self.renaming = Some(Renaming { tab: id, field });
        self.scroll_to_tab(ix);
        cx.notify();
    }

    /// Ends the renaming, keeping the name or not. When it was ended with
    /// the keyboard the terminal gets the keyboard back; when it was ended
    /// by a click elsewhere, that click has already decided where it is.
    pub(super) fn finish_rename(&mut self, keep: bool, refocus: bool, window: &mut Window, cx: &mut Context<Self>) {
        let Some(renaming) = self.renaming.take() else {
            return;
        };
        if keep {
            let typed = renaming.field.read(cx).text().to_string();
            if let Some(tab) = self.tabs.iter_mut().find(|tab| tab.id == renaming.tab) {
                tab.name = tabs::clean_name(&typed);
            }
            self.touch(cx);
        }
        if refocus {
            self.focus_current(window, cx);
        }
        cx.notify();
    }

    /// Puts the tabs of one project side by side, the projects in the order
    /// their first tab is in. The tab in front stays in front.
    pub(super) fn group_tabs(&mut self, cx: &mut Context<Self>) {
        let order = {
            let projects: Vec<Option<&Path>> =
                self.tabs.iter().map(|tab| self.tab_group(tab)).collect();
            let pinned: Vec<bool> = self.tabs.iter().map(|tab| tab.pinned).collect();
            tabs::grouped_order_pinned(&pinned, &projects)
        };
        if order.iter().enumerate().all(|(now, was)| now == *was) {
            return;
        }
        let front = self.tabs.get(self.active).map(|tab| tab.id);
        let mut old: Vec<Option<Tab>> = std::mem::take(&mut self.tabs).into_iter().map(Some).collect();
        self.tabs = order.iter().filter_map(|ix| old[*ix].take()).collect();
        self.active = front.and_then(|id| self.tabs.iter().position(|tab| tab.id == id)).unwrap_or(0);
        self.scroll_to_tab(self.active);
        self.touch(cx);
        cx.notify();
    }

    /// Carries the tab with this id to the place `to`; the one in front stays
    /// in front.
    pub(super) fn move_tab(&mut self, id: u64, to: usize, cx: &mut Context<Self>) {
        let Some(from) = self.tabs.iter().position(|tab| tab.id == id) else {
            return;
        };
        // A pinned tab stays among the pinned, and one that is not among the rest.
        let flags: Vec<bool> = self.tabs.iter().map(|tab| tab.pinned).collect();
        let to = tabs::clamp_move(&flags, from, to);
        if tabs::move_item(&mut self.tabs, from, to) {
            self.active = tabs::follow(self.active, from, to);
            self.scroll_to_tab(self.active);
            self.touch(cx);
            cx.notify();
        }
    }

    /// Pins the tab with this id to the start of the row, as a browser does (or takes it off): a pinned tab stands
    /// before the others, after the tabs pinned earlier; one that is unpinned goes right after the pinned.
    pub(super) fn set_pinned(&mut self, id: u64, pinned: bool, cx: &mut Context<Self>) {
        let Some(from) = self.tabs.iter().position(|tab| tab.id == id) else {
            return;
        };
        if self.tabs[from].pinned == pinned {
            return;
        }
        let flags: Vec<bool> = self.tabs.iter().map(|tab| tab.pinned).collect();
        let to = if pinned { tabs::place_pinned(&flags, from) } else { tabs::place_unpinned(&flags, from) };
        self.tabs[from].pinned = pinned;
        if tabs::move_item(&mut self.tabs, from, to) {
            self.active = tabs::follow(self.active, from, to);
        }
        self.closing_pinned.forget();
        self.scroll_to_tab(self.active);
        self.touch(cx);
        cx.notify();
    }

    /// Keeps the tab with this id with a project (or lets it go): the project it is grouped under, whatever its
    /// shell does.
    pub(super) fn set_kept_with(&mut self, id: u64, root: Option<PathBuf>, cx: &mut Context<Self>) {
        let Some(tab) = self.tabs.iter_mut().find(|tab| tab.id == id) else {
            return;
        };
        if tab.kept_with != root {
            tab.kept_with = root;
            self.touch(cx);
            cx.notify();
        }
    }

    /// A tab carried onto the tab at `to`: it goes there, and among the tabs of another project it is pinned to
    /// that one (carried back to its own, or to tabs that are in none, it is let go of).
    pub(super) fn drop_tab_on(&mut self, id: u64, to: usize, cx: &mut Context<Self>) {
        let Some(from) = self.tabs.iter().position(|tab| tab.id == id) else {
            return;
        };
        let pin = {
            let carried = &self.tabs[from];
            let natural = self.tab_project(carried).map(|found| found.root.as_path());
            let target = self.tabs.get(to).and_then(|tab| self.tab_group(tab));
            // Carried among the other kind of tab (a pinned one among the rest, or the reverse) it only moves: it
            // cannot stand there, so it does not join that project.
            if self.tabs.get(to).is_some_and(|other| other.pinned != carried.pinned) {
                carried.kept_with.clone()
            } else {
                tabs::pin_after_drop(carried.kept_with.as_deref(), natural, target)
            }
        };
        self.move_tab(id, to, cx);
        self.set_kept_with(id, pin, cx);
    }

    /// A tab carried onto the chip of a project's folded tabs: it joins them, after the last of them, pinned to
    /// the project.
    pub(super) fn drop_tab_on_project(&mut self, id: u64, root: &Path, cx: &mut Context<Self>) {
        let Some(from) = self.tabs.iter().position(|tab| tab.id == id) else {
            return;
        };
        let (at, pin) = {
            let groups: Vec<Option<&Path>> = self.tabs.iter().map(|tab| self.tab_group(tab)).collect();
            let carried = &self.tabs[from];
            let natural = self.tab_project(carried).map(|found| found.root.as_path());
            (tabs::place_in(&groups, from, root), tabs::pin_after_drop(carried.kept_with.as_deref(), natural, Some(root)))
        };
        self.move_tab(id, at, cx);
        self.set_kept_with(id, pin, cx);
    }

    /// Keeps the tab in front with the project it is grouped under: it stays among that project's tabs when its
    /// shell goes to another folder.
    pub(super) fn keep_front_tab(&mut self, cx: &mut Context<Self>) {
        let Some(tab) = self.tabs.get(self.active) else {
            return;
        };
        let id = tab.id;
        match self.tab_group(tab).map(Path::to_path_buf) {
            Some(root) => {
                let name = projects::name_of(&root);
                self.set_kept_with(id, Some(root), cx);
                self.say_here(format!("Kept with {name}: it stays among that project's tabs"), false, cx);
            }
            None => self.say_here("This tab is not in a project: there is nothing to keep it with".to_string(), true, cx),
        }
    }

    /// Lets the tab in front go of the project it was kept with: it goes with the project its shell is in.
    pub(super) fn let_go_front_tab(&mut self, cx: &mut Context<Self>) {
        let Some(tab) = self.tabs.get(self.active) else {
            return;
        };
        let id = tab.id;
        if tab.kept_with.is_none() {
            self.say_here("This tab is not kept with a project".to_string(), true, cx);
            return;
        }
        self.set_kept_with(id, None, cx);
        self.say_here("Let go: it goes with the project its shell is in".to_string(), false, cx);
    }

    // ---- closing tabs, and bringing one back ------------------------------

    /// A tab is asked to be closed (by a key, the menu or the wheel; not because its program ended). A pinned tab is
    /// asked about once: the same ask again, once the question could be read and in a few seconds, closes it.
    pub(super) fn request_close_tab(&mut self, ix: usize, window: &mut Window, cx: &mut Context<Self>) {
        self.request_close_tab_with(ix, false, window, cx);
    }

    /// The same, for a press that knows whether it is the second of a double click (`repeated`): that one is not the answer.
    pub(super) fn request_close_tab_with(&mut self, ix: usize, repeated: bool, window: &mut Window, cx: &mut Context<Self>) {
        let Some(tab) = self.tabs.get(ix) else {
            return;
        };
        let id = tab.id;
        if tab.pinned && !self.closing_pinned.press(id, Instant::now(), repeated) {
            self.say_here("Close pinned tab? Close it again to confirm".to_string(), false, cx);
            return;
        }
        self.closing_pinned.forget();
        if self.tmux_close_tab(ix, repeated, cx) {
            return;
        }
        self.close_tab_at(ix, window, cx);
    }

    /// Closes the tabs but the one with this id (or only those after it), as they stand in the strip or in the
    /// sidebar's list; the pinned ones are left. The one that was kept is the tab in front after.
    pub(super) fn close_tabs_but(&mut self, keep: u64, after_only: bool, window: &mut Window, cx: &mut Context<Self>) {
        let Some(kept) = self.tabs.iter().position(|tab| tab.id == keep) else {
            return;
        };
        let order = self.listed_tabs(window, cx).unwrap_or_else(|| (0..self.tabs.len()).collect());
        let flags: Vec<bool> = self.tabs.iter().map(|tab| tab.pinned).collect();
        let doomed: Vec<u64> =
            tabs::to_close(&order, &flags, kept, after_only).into_iter().map(|ix| self.tabs[ix].id).collect();
        if doomed.is_empty() {
            self.say_here("There is no tab to close".to_string(), true, cx);
            return;
        }
        for id in doomed {
            if let Some(ix) = self.tabs.iter().position(|tab| tab.id == id) {
                self.close_tab_at(ix, window, cx);
            }
        }
        if let Some(ix) = self.tabs.iter().position(|tab| tab.id == keep) {
            self.select_tab_at(ix, window, cx);
        }
    }

    /// Closes the tabs of the project the tab in front is grouped under, the pinned ones left. It says how many and asks
    /// once, as a pinned tab does: the same ask again, once the question could be read and in a few seconds, closes them.
    pub(super) fn close_project_tabs(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(root) = self.tab_root_at(self.active) else {
            self.say_here("This tab is not in a project: there are no tabs of it to close".to_string(), true, cx);
            return;
        };
        let doomed: Vec<u64> = {
            let groups: Vec<Option<&Path>> = self.tabs.iter().map(|tab| self.tab_group(tab)).collect();
            let pinned: Vec<bool> = self.tabs.iter().map(|tab| tab.pinned).collect();
            tabs::of_project(&groups, &pinned, &root).into_iter().map(|ix| self.tabs[ix].id).collect()
        };
        let name = projects::name_of(&root);
        if doomed.is_empty() {
            self.say_here(format!("The tabs of {name} are pinned: there is none to close"), true, cx);
            return;
        }
        if doomed.len() >= self.tabs.len() {
            self.say_here(format!("All the tabs are of {name}: closing them would leave none"), true, cx);
            return;
        }
        if !self.closing_project.press(root, Instant::now(), false) {
            self.say_here(format!("Close the {} tabs of {name}? Do it again to confirm", doomed.len()), false, cx);
            return;
        }
        for id in doomed {
            if let Some(ix) = self.tabs.iter().position(|tab| tab.id == id) {
                self.close_tab_at(ix, window, cx);
            }
        }
    }

    /// What the tab at `ix` says of itself, kept as it is closed so that one like it can be brought back: where it
    /// was, what it was called and marked with, whether it was pinned, and the session of the agent in it when that can
    /// be gone back to. The program itself is not kept: closing a tab ends it.
    fn closed_record(&self, ix: usize, cx: &gpui_kit::App) -> Option<ClosedTab> {
        let tab = self.tabs.get(ix)?;
        let pane = self.panes.get(&tab.focused)?;
        let terminal = pane.terminal.read(cx);
        // Only an agent that said which session it is in, and with an id that can be typed, is gone back to.
        let resume = self.switch_of(tab.focused, cx).and_then(|switch| {
            let session = switch.session?;
            switch.product.resume(&session)?;
            Some((switch.product, session, switch.from == Form::Chat))
        });
        Some(ClosedTab {
            title: self.tab_label(ix, cx).0,
            name: tab.name.clone(),
            mark: pane.mark.text(),
            pinned: tab.pinned,
            kept_with: tab.kept_with.as_ref().map(|root| root.to_string_lossy().into_owned()),
            cwd: terminal.cwd.as_ref().map(|dir| dir.to_string_lossy().into_owned()),
            agent: resume.as_ref().map(|(product, _, _)| product.key().to_string()),
            session: resume.as_ref().map(|(_, session, _)| session.clone()),
            chat: resume.is_some_and(|(_, _, chat)| chat),
        })
    }

    /// The tab at `ix` is about to go: it is kept to be reopened, and, where motion is wanted, its picture stays for a
    /// moment on its way out (see `Leaving`).
    fn note_closing(&mut self, ix: usize, cx: &mut Context<Self>) {
        if let Some(record) = self.closed_record(ix, cx) {
            tabs::remember(&mut self.closed, record);
        }
        let Some(tab) = self.tabs.get(ix) else {
            return;
        };
        let id = tab.id;
        let next = self.tabs.get(ix + 1).map(|tab| tab.id);
        let rows = self.sidebar_rows(cx);
        let sections = crate::sidebar::sections(&rows, self.sidebar.activity, &[]);
        let anchor = crate::sidebar::anchor_of(&rows, &sections, ix);
        // Pictures of tabs that were closed a moment ago and stood before this one, or under it, now stand before the
        // one after it, or under the one above: they do not jump to the end.
        for ghost in &mut self.leaving {
            if ghost.next == Some(id) {
                ghost.next = next;
            }
            if ghost.above == Some(id) {
                ghost.above = anchor.as_ref().and_then(|(_, _, above)| *above);
            }
        }
        // Nothing for motion that is not wanted, for the overview (which has its own way of going), or for the last tab.
        if !widgets::moves() || self.overview.is_some() || self.tabs.len() < 2 {
            return;
        }
        let Some(row) = rows.get(ix).cloned() else {
            return;
        };
        // The chips of the pinned tabs are not in the strip that is moved, so a tab is the one it is among the others.
        let pinned_chips = self.tabs.iter().take_while(|tab| tab.pinned).count();
        let width = if tab.pinned {
            tabs::PINNED_WIDTH
        } else {
            tabs::slot_of(&self.strip_items(), ix)
                .and_then(|slot| slot.checked_sub(pinned_chips))
                .and_then(|slot| self.tab_scroll.bounds_for_item(slot))
                .map_or(tabs::MIN_WIDTH, |bounds| f32::from(bounds.size.width))
        };
        let height = self.side_row_height(&row, cx);
        let (group, above) = match anchor {
            Some((pinned, project, above)) => ((pinned, project), above),
            None => ((tab.pinned, None), None),
        };
        self.leaving.retain(|ghost| tabs::is_closing(ghost.since.elapsed()));
        self.leaving.push(Leaving { serial: id, since: Instant::now(), row, width, height, next, group, above });
        cx.spawn(async move |this, cx| {
            cx.background_executor().timer(tabs::CLOSING + Duration::from_millis(40)).await;
            let _ = this.update(cx, |this, cx| {
                this.leaving.retain(|ghost| tabs::is_closing(ghost.since.elapsed()));
                cx.notify();
            });
        })
        .detach();
    }

    /// Brings back a tab that was closed: the latest, or the one at `at` in the list of them. A new tab opens in the
    /// folder it was in, with its name, its mark, its pin and the project it was kept with; one that had an agent
    /// with a session goes back to that session the way the sessions card does, and any other is a new shell.
    pub(super) fn reopen_closed_tab(&mut self, at: usize, window: &mut Window, cx: &mut Context<Self>) {
        if self.palette.is_some() {
            self.close_palette(window, cx);
        }
        if at >= self.closed.len() {
            self.say_here("No tab was closed lately".to_string(), true, cx);
            return;
        }
        let closed = self.closed.remove(at);
        let cwd = closed.cwd.as_ref().map(PathBuf::from);
        // A folder that is gone (on this Mac; another computer is not looked at from here) is said, and the tab
        // is not made in a place that is not there.
        if self.machine.is_none()
            && let Some(dir) = cwd.as_ref().filter(|dir| !dir.is_dir())
        {
            let shown = projects::shown(dir, crate::procinfo::home().as_deref());
            self.say_here(format!("{shown} is not there any more."), true, cx);
            self.touch(cx);
            cx.notify();
            return;
        }
        let resume = closed
            .agent
            .as_deref()
            .and_then(crate::sessions::Product::named)
            .zip(closed.session.as_deref())
            .and_then(|(product, session)| product.resume_pane(session, closed.chat));
        let input = resume.as_ref().map(|(command, _)| format!("{command}\r"));
        self.open_tab(cwd, input, window, cx);
        let id = self.next_tab - 1;
        let Some(ix) = self.tabs.iter().position(|tab| tab.id == id) else {
            return;
        };
        let focused = self.tabs[ix].focused;
        self.tabs[ix].name = closed.name.clone();
        self.tabs[ix].kept_with = closed.kept_with.as_ref().map(PathBuf::from);
        if let Some(pane) = self.panes.get_mut(&focused) {
            pane.mark = closed.mark.as_deref().map(Mark::parse).unwrap_or_default();
        }
        if let Some((_, session)) = &resume {
            self.pane_resumes(focused, session, cx);
        }
        self.set_pinned(id, closed.pinned, cx);
        let said = if resume.is_some() {
            format!("Reopened {} (back in its session)", closed.title)
        } else {
            "Reopened (the program was not restored)".to_string()
        };
        self.say_here(said, false, cx);
        self.touch(cx);
        cx.notify();
    }

    // ---- dividers --------------------------------------------------------

    pub(super) fn drag_divider(&mut self, event: &MouseMoveEvent, cx: &mut Context<Self>) {
        let Some(drag) = &self.drag else {
            return;
        };
        if event.pressed_button != Some(MouseButton::Left) {
            self.drag = None;
            self.touch(cx);
            return;
        }
        let along = match drag.axis {
            Axis::Columns => event.position.x,
            Axis::Rows => event.position.y,
        };
        let ratio = layout::ratio_for(drag.parent, drag.axis, GAP, f32::from(along));
        let path = drag.path.clone();
        if let Some(tab) = self.tabs.get_mut(self.active) {
            tab.root.set_ratio(&path, ratio);
            let (axis, parent) = (drag.axis, drag.parent);
            self.tmux_dragged(&path, axis, parent, ratio, cx);
            self.touch(cx);
            cx.notify();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_last_pane_of_a_pinned_tab_asks_before_it_is_closed_and_a_pane_of_a_split_does_not() {
        assert!(closing_asks(true, 1), "closing it is closing the pinned tab");
        assert!(!closing_asks(true, 2), "a pane of a split goes, and the tab stays");
        assert!(!closing_asks(false, 1), "a tab that is not pinned closes at once");
        assert!(!closing_asks(false, 4));
    }
}
