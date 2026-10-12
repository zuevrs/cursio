use super::*;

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
        let cwd = self.current_directory(cx);
        let new = self.spawn_pane(cwd, input, window, cx);
        let tab = &mut self.tabs[self.active];
        tab.root.split(target, new, axis);
        tab.focused = new;
        self.focus_current(window, cx);
        self.touch(cx);
        cx.notify();
    }

    pub(super) fn close_pane_by_id(&mut self, id: PaneId, window: &mut Window, cx: &mut Context<Self>) {
        let Some(ix) = self.tabs.iter().position(|tab| tab.root.contains(id)) else {
            return;
        };
        let order = self.tabs[ix].root.leaves();
        let position = order.iter().position(|pane| *pane == id).unwrap_or(0);
        let root = std::mem::replace(&mut self.tabs[ix].root, Node::Leaf(id));
        match root.remove(id) {
            Some(rest) => {
                let tab = &mut self.tabs[ix];
                tab.root = rest;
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
                self.tabs.remove(ix);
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
        let tab = self.tabs.remove(ix);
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
        if let Some(name) = &tab.name {
            return (name.clone(), None);
        }
        self.panes
            .get(&tab.focused)
            .map(|pane| {
                let terminal = pane.terminal.read(cx);
                let name = terminal.heading();
                let folder = terminal.folder().filter(|folder| *folder != name);
                (name, folder)
            })
            .unwrap_or_default()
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
            tabs::grouped_order(&projects)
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
        if tabs::move_item(&mut self.tabs, from, to) {
            self.active = tabs::follow(self.active, from, to);
            self.scroll_to_tab(self.active);
            self.touch(cx);
            cx.notify();
        }
    }

    /// Pins the tab with this id to a project (or lets it go): the project it is grouped under, whatever its
    /// shell does.
    pub(super) fn set_pin(&mut self, id: u64, root: Option<PathBuf>, cx: &mut Context<Self>) {
        let Some(tab) = self.tabs.iter_mut().find(|tab| tab.id == id) else {
            return;
        };
        if tab.pinned != root {
            tab.pinned = root;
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
            tabs::pin_after_drop(carried.pinned.as_deref(), natural, target)
        };
        self.move_tab(id, to, cx);
        self.set_pin(id, pin, cx);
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
            (tabs::place_in(&groups, from, root), tabs::pin_after_drop(carried.pinned.as_deref(), natural, Some(root)))
        };
        self.move_tab(id, at, cx);
        self.set_pin(id, pin, cx);
    }

    /// Pins the tab in front to the project it is grouped under: it stays among that project's tabs when its
    /// shell goes to another folder.
    pub(super) fn pin_front_tab(&mut self, cx: &mut Context<Self>) {
        let Some(tab) = self.tabs.get(self.active) else {
            return;
        };
        let id = tab.id;
        match self.tab_group(tab).map(Path::to_path_buf) {
            Some(root) => {
                let name = projects::name_of(&root);
                self.set_pin(id, Some(root), cx);
                self.say_here(format!("Pinned to {name}: it stays among that project's tabs"), false, cx);
            }
            None => self.say_here("This tab is not in a project: there is nothing to pin it to".to_string(), true, cx),
        }
    }

    /// Lets the tab in front go of the project it was pinned to: it goes with the project its shell is in.
    pub(super) fn unpin_front_tab(&mut self, cx: &mut Context<Self>) {
        let Some(tab) = self.tabs.get(self.active) else {
            return;
        };
        let id = tab.id;
        if tab.pinned.is_none() {
            self.say_here("This tab is not pinned".to_string(), true, cx);
            return;
        }
        self.set_pin(id, None, cx);
        self.say_here("Unpinned: it goes with the project its shell is in".to_string(), false, cx);
    }

    // ---- dividers --------------------------------------------------------

    pub(super) fn drag_divider(&mut self, event: &MouseMoveEvent, cx: &mut Context<Self>) {
        let Some(drag) = &self.drag else {
            return;
        };
        if event.pressed_button != Some(MouseButton::Left) {
            self.drag = None;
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
            cx.notify();
        }
    }
}
