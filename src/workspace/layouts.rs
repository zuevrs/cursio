//! Named layouts of a project, in the window. `Layouts...` lists the layouts that were kept for the project of the tab in front and puts one back; a name typed that none has keeps the tabs as they stand
//! under it; `Delete layout...` takes one away. What a layout is, and what putting it back does to the tabs, is `named_layouts.rs`, tested without a window: it moves the panes that are open and never starts
//! one or closes one, so a draft, a reading place and a program in a Terminal are where they were. This file takes the tabs as they stand (`layout_live`), puts the tabs of the plan in (`put_tabs`), fits the
//! window to the screens that there are (`fit_window_to`) and says what came of it in the line at the foot.

use super::*;
use crate::named_layouts as named;
use std::collections::{BTreeMap, BTreeSet};

/// What the least size is that the window is fitted to, as the window that was saved is opened at (`app::saved_place`).
const LEAST_SIZE: (f32, f32) = (560.0, 360.0);

/// The platform moves a window off a disconnected display. It can leave the window larger than the
/// remaining work area. Fit it without selecting a layout, activating the window or moving its panes.
pub(super) fn watch_display(window: &Window, cx: &gpui_kit::App) -> [Subscription; 2] {
    let handle = window.window_handle();
    let last = Rc::new(Cell::new(window.display(cx).map(|display| display.id())));
    let moved = window.observe_window_display({
        let last = last.clone();
        move |window, cx| {
            // The window can move before the platform reports the removal. Keep the old id until that
            // report if it has already disappeared from the list of connected screens.
            if let Some(display) = window.display(cx)
                && last.get().is_none_or(|id| cx.displays().iter().any(|screen| screen.id() == id))
            {
                last.set(Some(display.id()));
            }
        }
    });
    // A dock can disconnect the old screen before the system has a replacement. Only the first
    // connection after such a gap should finish the pending fit. Other connections leave the window alone.
    let waiting = Rc::new(Cell::new(false));
    let changed = cx.observe_displays(move |event, cx| {
        match event {
            gpui_kit::DisplayEvent::Removed(id) if last.get() == Some(id) => {}
            gpui_kit::DisplayEvent::Added(_) if waiting.replace(false) => {}
            _ => return,
        }
        let last = last.clone();
        let waiting = waiting.clone();
        cx.defer(move |cx| {
            let _ = handle.update(cx, |_, window, cx| {
                let display = window.display(cx).or_else(|| cx.primary_display());
                waiting.set(display.is_none());
                last.set(display.as_ref().map(|screen| screen.id()));
                let Some(display) = display else { return };
                if window.is_fullscreen() || window.is_maximized() {
                    return;
                }
                let here = window.bounds();
                let room = display.visible_bounds();
                let wanted = (f32::from(here.size.width), f32::from(here.size.height));
                let (width, height) = size_in_room(wanted, frame_of(here), frame_of(room), LEAST_SIZE);
                if width < wanted.0 || height < wanted.1 {
                    window.resize(gpui_kit::size(gpui_kit::px(width.min(wanted.0)), gpui_kit::px(height.min(wanted.1))));
                }
            });
        });
    });
    [moved, changed]
}

/// What the window keeps for the layouts and for the comparison that may be going on (`compare_panes.rs`).
#[derive(Default)]
pub(super) struct Kept {
    /// The layouts of this Computer, as its layout file has them (`State::layouts`).
    pub(super) list: Vec<named::Layout>,
    /// The comparison that is going on, while one is.
    pub(super) compare: Option<crate::compare::Compare>,
}

impl Kept {
    /// What a window begins with: the layouts of the file where the window keeps its layout, and none where it does not.
    pub(super) fn from_saved(state: &State, persist: bool) -> Kept {
        Kept { list: if persist { state.layouts.clone() } else { Vec::new() }, compare: None }
    }
}

impl Workspace {
    /// The layouts as the layout file keeps them.
    pub(super) fn layouts_saved(&self) -> Vec<named::Layout> {
        self.layouts.list.clone()
    }

    /// The folder of the project the tab at `ix` is grouped under, as a layout names its project: empty for a tab that is in none.
    pub(super) fn layout_project(&self, ix: usize) -> String {
        self.tab_root_at(ix).map(|root| root.to_string_lossy().into_owned()).unwrap_or_default()
    }

    /// The places in the row of the tabs of the project `project`.
    pub(super) fn layout_places(&self, project: &str) -> Vec<usize> {
        (0..self.tabs.len()).filter(|ix| self.layout_project(*ix) == project).collect()
    }

    /// The session of the agent in a pane, as the program told it: what finds a Thread again in any run of the session server.
    fn pane_session(&self, id: PaneId, cx: &gpui_kit::App) -> Option<String> {
        self.saved_agent_for(id, cx).and_then(|agent| agent.session)
    }

    /// The tabs at `places` as a switch needs to know them: the arrangement of each, the panes that float over it and how each stands, and the session of every pane whose agent told one.
    pub(super) fn layout_live(&self, places: &[usize], cx: &gpui_kit::App) -> named::Live {
        let mut sessions = BTreeMap::new();
        let mut tabs = Vec::new();
        for tab in places.iter().filter_map(|ix| self.tabs.get(*ix)) {
            let floats: Vec<PaneId> = self.float.of(tab.id).iter().map(|float| float.pane).collect();
            let frames = self.float.of(tab.id).iter().map(|float| float::to_state(float, None)).collect();
            for pane in self.float.panes(tab) {
                if let Some(session) = self.pane_session(pane, cx) {
                    sessions.insert(pane, session);
                }
            }
            tabs.push(named::LiveTab {
                id: tab.id,
                root: tab.root.clone(),
                floats,
                frames,
                floated: Vec::new(),
                focused: tab.focused,
                name: tab.name.clone(),
                kept_with: tab.kept_with.clone(),
                pinned: tab.pinned,
                zoomed: self.zoom_to_save(tab),
            });
        }
        named::Live { run: self.session.server_id(), tabs, sessions }
    }

    /// The layout of `project` named `name`, taken from the tabs at `places` as they stand now.
    fn layout_taken(&self, name: &str, project: &str, places: &[usize], live: &named::Live, cx: &gpui_kit::App) -> named::Layout {
        let cwd_of = |id: PaneId| -> Option<String> {
            let terminal = self.panes.get(&id)?.terminal.read(cx);
            terminal.cwd.as_ref().map(|dir| dir.to_string_lossy().into_owned())
        };
        let front = places.iter().position(|ix| *ix == self.active);
        named::capture(name, project, live, front, self.window_state, &cwd_of, &|id| self.pane_name(id, cx))
    }

    /// The floats of the tab at `ix` join its arrangement, so that every pane of the tab is in a tree: false where one could not, and the tab still has it floating.
    pub(super) fn dock_all_floats(&mut self, ix: usize) -> bool {
        let Some(tab) = self.tabs.get(ix) else {
            return true;
        };
        let id = tab.id;
        let floating: Vec<PaneId> = self.float.of(id).iter().map(|float| float.pane).collect();
        for pane in floating {
            self.dock_float(ix, pane);
        }
        self.float.of(id).is_empty()
    }

    /// What a layout holds, as a quiet line under its name: how many tabs and panes, and how many of the panes are not open now (they stay in the layout, and come back when they are).
    fn layout_detail(layout: &named::Layout, live: &named::Live) -> String {
        let (tabs, panes) = named::counts(layout);
        let detail = format!("{} \u{b7} {}", tr_n!(tabs, "{n} tab", "{n} tabs"), tr_n!(panes, "{n} pane", "{n} panes"));
        match named::plan(layout, live).missing.len() {
            0 => detail,
            missing => format!("{detail} \u{b7} {}", tr_f!("{n} not open", n = missing)),
        }
    }

    /// The rows of the page of the layouts of `project`: each named one in the order it was made, and last the one that puts back what the last switch took away. `delete` makes the rows of the page that takes
    /// one away, which has no such row.
    fn layout_entries(&self, project: &str, delete: bool, cx: &gpui_kit::App) -> Vec<Entry> {
        let places = self.layout_places(project);
        let live = self.layout_live(&places, cx);
        let mut entries: Vec<Entry> = named::of_project(&self.layouts.list, project)
            .into_iter()
            .map(|layout| {
                let pick = if delete { named::Pick::Delete(layout.name.clone()) } else { named::Pick::Switch(layout.name.clone()) };
                Entry::layout(pick, &layout.name, Some(Self::layout_detail(layout, &live)))
            })
            .collect();
        if !delete && let Some(held) = named::previous(&self.layouts.list, project) {
            entries.push(Entry::layout(named::Pick::Undo, tr!("Back to the layout from before"), Some(Self::layout_detail(held, &live))));
        }
        entries
    }

    /// Whether the project of the tab in front has a layout to take away.
    pub(super) fn has_layouts_here(&self) -> bool {
        self.tabs.get(self.active).is_some() && !named::of_project(&self.layouts.list, &self.layout_project(self.active)).is_empty()
    }

    /// `Layouts...`: the page of the layouts of the project of the tab in front, in a palette of its own as the other lists are opened (one that is open is put away first).
    pub(super) fn open_layouts(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.tabs.get(self.active).is_none() {
            return;
        }
        if self.palette.is_some() {
            self.close_palette(window, cx);
        }
        let project = self.layout_project(self.active);
        let entries = self.layout_entries(&project, false, cx);
        let theme = self.theme;
        let palette = cx.new(|cx| Palette::layouts(entries, tr!("No layouts yet: type a name to keep the tabs of this project").to_string(), theme, window, cx));
        self.show_palette(palette, window, cx);
    }

    /// `Delete layout...`: the same layouts, to take the one that is picked away.
    pub(super) fn open_delete_layout(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.tabs.get(self.active).is_none() {
            return;
        }
        if self.palette.is_some() {
            self.close_palette(window, cx);
        }
        let project = self.layout_project(self.active);
        let entries = self.layout_entries(&project, true, cx);
        let theme = self.theme;
        let palette = cx.new(|cx| Palette::layouts_to_delete(entries, tr!("This project has no layouts to delete").to_string(), theme, window, cx));
        self.show_palette(palette, window, cx);
    }

    /// A row of a page of layouts was picked.
    pub(super) fn layout_picked(&mut self, pick: named::Pick, window: &mut Window, cx: &mut Context<Self>) {
        match pick {
            named::Pick::Switch(name) => self.switch_layout(Some(&name), window, cx),
            named::Pick::Undo => self.switch_layout(None, window, cx),
            // A layout is of the tabs and not of the temporary tab that a comparison makes: the two panes go home first. The project is the one the page was of, which is read before they do: the tab
            // that comes to the front when the comparison ends can be another project's.
            named::Pick::Save(name) => {
                let project = self.layout_project(self.active);
                self.end_compare(window, cx);
                self.save_layout(&project, &name, cx);
            }
            named::Pick::Delete(name) => self.delete_layout(&name, cx),
        }
    }

    /// The tabs of the project `project` (the one of the tab in front when the page was opened) are kept under `name`: the layout of that name is replaced where there is one.
    pub(super) fn save_layout(&mut self, project: &str, name: &str, cx: &mut Context<Self>) {
        if self.tabs.get(self.active).is_none() {
            return;
        }
        let places = self.layout_places(project);
        let live = self.layout_live(&places, cx);
        let layout = self.layout_taken(name, project, &places, &live, cx);
        let words = match named::save(&mut self.layouts.list, layout, &live) {
            Ok((named::Saved::Added, _)) => tr_f!("Saved layout \u{201c}{name}\u{201d}", name = name),
            Ok((named::Saved::Replaced { .. }, _)) => tr_f!("Replaced layout \u{201c}{name}\u{201d}", name = name),
            Err(named::Refused::TooMany) => {
                self.say_here(tr!("This project keeps the most layouts it can: delete one first").to_string(), true, cx);
                return;
            }
            Err(named::Refused::Reserved) => {
                self.say_here(tr!("top, row, col and grid are built-in arrangements: use another name").to_string(), true, cx);
                return;
            }
            Err(named::Refused::NoName | named::Refused::NoTabs) => return,
        };
        self.touch(cx);
        self.say_here(words, false, cx);
        cx.notify();
    }

    /// The layout of that name is taken away; what it held is not kept anywhere else.
    pub(super) fn delete_layout(&mut self, name: &str, cx: &mut Context<Self>) {
        if self.tabs.get(self.active).is_none() {
            return;
        }
        let project = self.layout_project(self.active);
        if named::remove(&mut self.layouts.list, &project, name).is_some() {
            self.touch(cx);
            self.say_here(tr_f!("Deleted layout \u{201c}{name}\u{201d}", name = name), false, cx);
            cx.notify();
        }
    }

    /// The layout of that name (`Some`) or the one that the last switch left behind (`None`) is put back over the tabs of its project. What is open is moved into the shape that was kept and nothing is
    /// started or closed; a pane that is not open is left out and said, and stays in the layout. A comparison that is on is ended first, so that the tabs are the tabs.
    pub(super) fn switch_layout(&mut self, name: Option<&str>, window: &mut Window, cx: &mut Context<Self>) {
        // The page that this is a pick of was opened for the project of the tab in front, which is the comparison's while two panes are compared: the project is read before the comparison ends, for the
        // tab that comes to the front when it does can be another project's, and a layout of the page would not be found there.
        let project = self.layout_project(self.active);
        self.end_compare(window, cx);
        if self.tabs.get(self.active).is_none() {
            return;
        }
        let found = match name {
            Some(name) => named::find_named(&self.layouts.list, &project, name),
            None => named::previous(&self.layouts.list, &project),
        };
        let Some(layout) = found.cloned() else {
            return;
        };
        let label = name.map_or_else(|| tr!("Back to the layout from before").to_string(), str::to_string);
        let places = self.layout_places(&project);
        let live = self.layout_live(&places, cx);
        let looked = named::plan(&layout, &live);
        // The way back has no name of its own to say: the words for it are about "the layout from before".
        let undo = name.is_none();
        if looked.nothing_open() {
            let words = if undo { tr!("Nothing of the layout from before is open now").to_string() } else { tr_f!("Nothing of layout \u{201c}{name}\u{201d} is open now", name = label) };
            self.say_here(words, true, cx);
            return;
        }
        if !looked.changed {
            self.fit_window_to(layout.window, window, cx);
            let words = if undo { tr!("The layout from before is in place already").to_string() } else { tr_f!("Layout \u{201c}{name}\u{201d} is already in place", name = label) };
            self.say_here(words, false, cx);
            return;
        }
        // What this takes away is kept for the way back, as it stands with its floats.
        let held = self.layout_taken(&label, &project, &places, &live, cx);
        for ix in places.iter().copied() {
            if !self.dock_all_floats(ix) {
                self.say_here(tr!("A floating pane could not be put in its tab, so nothing was moved").to_string(), true, cx);
                return;
            }
        }
        // Every pane is in a tree now; each tab remembers how its floats stood, so that the ones this layout does not name float again.
        let live = self.layout_live(&places, cx).after_docking(&live);
        let plan = named::plan(&layout, &live);
        self.put_tabs(&places, &plan, window, cx);
        named::keep_behind(&mut self.layouts.list, &project, "previous", held);
        self.fit_window_to(layout.window, window, cx);
        let words = match (undo, plan.missing.len()) {
            (false, 0) => tr_f!("Switched to layout \u{201c}{name}\u{201d}", name = label),
            (false, missing) => tr_f!("Switched to layout \u{201c}{name}\u{201d}; {missing} not open", name = label, missing = missing),
            (true, 0) => tr!("Went back to the layout from before").to_string(),
            (true, missing) => tr_f!("Went back to the layout from before; {missing} not open", missing = missing),
        };
        self.say_here(words, false, cx);
    }

    /// The tabs of a project at `places` are replaced by the tabs of `plan`, at the place where the first of them stood: a tab that goes on keeps its number and what hangs on it (its panel, its place in the
    /// lists), a tab that was made gets a new one, and a tab that no pane is left in ends with nothing closed (its panes are in other tabs). The pinned tabs stand first, as everywhere in the row. The
    /// panes that the layout kept floating float again, each in the corner and the size it had.
    fn put_tabs(&mut self, places: &[usize], plan: &named::Plan, window: &mut Window, cx: &mut Context<Self>) {
        let active_id = self.tabs.get(self.active).map(|tab| tab.id);
        let first = places.first().copied().unwrap_or(self.tabs.len());
        let mut was: Vec<Tab> = Vec::new();
        for ix in places.iter().rev() {
            if *ix < self.tabs.len() {
                was.push(self.tabs.remove(*ix));
            }
        }
        let stays: BTreeSet<u64> = plan.tabs.iter().filter_map(|made| made.id).collect();
        for gone in was.iter().filter(|tab| !stays.contains(&tab.id)) {
            self.goto.forget_tab(gone.id);
            self.float.forget_tab(gone.id);
        }
        let mut made_tabs: Vec<Tab> = Vec::new();
        let mut floating: Vec<(u64, &named::MadeFloat)> = Vec::new();
        for made in &plan.tabs {
            let id = made.id.unwrap_or_else(|| {
                let id = self.next_tab;
                self.next_tab += 1;
                id
            });
            floating.extend(made.floats.iter().map(|float| (id, float)));
            made_tabs.push(Tab { id, root: made.root.clone(), focused: made.focused, name: made.name.clone(), kept_with: made.kept_with.clone(), pinned: made.pinned, zoomed: made.zoomed });
        }
        let front_id = plan.front.and_then(|at| made_tabs.get(at)).map(|tab| tab.id);
        let at = first.min(self.tabs.len());
        self.tabs.splice(at..at, made_tabs).for_each(drop);
        // The panes that floated float again where they stood: the plan names them by the panes that are open, so the frame is read as it is.
        for (tab, made) in floating {
            self.float.add(tab, float::from_state(&made.frame, made.pane, &Some));
        }
        self.tabs.sort_by_key(|tab| !tab.pinned);
        let want = front_id.or(active_id);
        self.active = want.and_then(|id| self.tabs.iter().position(|tab| tab.id == id)).unwrap_or(0);
        self.forget_gone_chosen();
        self.scroll_to_tab(self.active);
        self.after_move(window, cx);
    }

    /// The window is made the size that was kept, fitted to the screens there are now: whole on a screen, not below the least it works at (`WindowState::placed`), and no bigger than what is left of the
    /// screen it stands on from its corner (`size_in_room`). A window that is full screen or maximized, or has no screen to be put on, is left as it is. GPUI moves no window that is open, so where it
    /// stands is the person's (a window that is opened again goes to its kept place).
    fn fit_window_to(&mut self, saved: Option<crate::config::WindowState>, window: &mut Window, cx: &mut Context<Self>) {
        let Some(saved) = saved else {
            return;
        };
        if window.is_fullscreen() || window.is_maximized() {
            return;
        }
        let Some((bounds, _)) = crate::app::place_on_screens(saved, LEAST_SIZE, cx) else {
            return;
        };
        let here = window.bounds();
        // The screen the window is on; a window that names a screen that is gone (the system has not said yet where it went) is counted on the main one, as the window of an agent is.
        let room = window.display(cx).or_else(|| cx.primary_display()).map(|display| display.visible_bounds());
        let wanted = (f32::from(bounds.size.width), f32::from(bounds.size.height));
        let (width, height) = room.map_or(wanted, |room| size_in_room(wanted, frame_of(here), frame_of(room), LEAST_SIZE));
        if (f32::from(here.size.width) - width).abs() > 2.0 || (f32::from(here.size.height) - height).abs() > 2.0 {
            window.resize(gpui_kit::size(gpui_kit::px(width), gpui_kit::px(height)));
        }
    }
}

fn frame_of(bounds: gpui_kit::Bounds<gpui_kit::Pixels>) -> (f32, f32, f32, f32) {
    (f32::from(bounds.origin.x), f32::from(bounds.origin.y), f32::from(bounds.size.width), f32::from(bounds.size.height))
}

/// How big the window is made when it is asked to be `wanted` (wide, high), it stands at `current` (left, top, wide, high) and its screen leaves `room` (left, top, wide, high) for windows; the window and the screen are
/// counted from the same corner (`Window::bounds`, `PlatformDisplay::visible_bounds`). A window that is made bigger grows to the right and down from where it stands, so one that was kept on a bigger screen, or
/// on a monitor that was unplugged since, would reach past the right edge or the foot of this one, with the field of its Thread out of sight. It is made no bigger than what is left from its corner, and never
/// smaller than `least`, which is where it stops working. A place that is not a number sets no limit.
pub(super) fn size_in_room(wanted: (f32, f32), current: (f32, f32, f32, f32), room: (f32, f32, f32, f32), least: (f32, f32)) -> (f32, f32) {
    if ![wanted.0, wanted.1, current.0, current.1, current.2, current.3, room.0, room.1, room.2, room.3].iter().all(|value| value.is_finite()) {
        return wanted;
    }
    // A window wholly on a disconnected display has no usable anchor on either axis. Check its current extent
    // before growing it to the saved size, which could reach onto this screen even when the window does not.
    let (x, y, width, height) = current;
    let outside = x + width <= room.0 || y + height <= room.1 || x >= room.0 + room.2 || y >= room.1 + room.3;
    let at = if outside { (room.0, room.1) } else { (x, y) };
    let width = room.2 - (at.0 - room.0).max(0.0);
    let height = room.3 - (at.1 - room.1).max(0.0);
    (wanted.0.min(width).max(least.0), wanted.1.min(height).max(least.1))
}
