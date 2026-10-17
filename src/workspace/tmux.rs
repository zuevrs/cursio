//! A session of tmux as tabs. The server follows the session over tmux's control mode (`tmuxsrv`) and tells the window, whenever
//! it changes, what the session is: its windows, how each is laid out, which pane has the keyboard. Here that is made into what
//! the window already has: a tab for each window of tmux, the panes of a window as splits that have the shares tmux gave them,
//! and a name that follows tmux's. What a person does to the tabs is asked of tmux (a new tab is `new-window`, a split is
//! `split-window`, closing a tab is `kill-window`) and the tabs change when tmux says it was done: tmux is where the session is,
//! so two clients of one session, this window and a terminal, agree.

use super::*;
use crate::palette::{Ask, Entry, Palette};
use crate::tmuxcc::{self, Attach, Cell, Op, SessionRow, State};

/// How long the tabs of a session that ended stay, read-only, with what tmux said over them.
const LINGER: Duration = Duration::from_millis(2500);

/// How long the room for panes, or a divider, has to stay as it is before tmux is told.
const SETTLE: Duration = Duration::from_millis(180);

/// How long the sessions that were listed stay among the rows of the one search.
const LISTED_FOR: Duration = Duration::from_secs(90);

/// What the window knows of the sessions of tmux it shows.
#[derive(Default)]
pub(super) struct Tmux {
    /// What is attached, by the number the server gave it.
    groups: HashMap<u32, Group>,
    /// What the server listed last, and until when it is offered; whether the list is being waited for.
    sessions: Vec<SessionRow>,
    listed: Option<Instant>,
    listing: bool,
    /// `tmux -L`: which server of tmux the list is of; none is the default one.
    socket: Option<String>,
    /// How many answers are waited for, so that a refusal that nobody waits for is not taken for tmux's.
    asked: u32,
    /// The tab a second close is awaited for, and when the first came.
    confirm: confirm::Confirm<u64>,
    /// What tmux was last told the room for panes is, and what it is now since when.
    sent: Option<(u16, u16)>,
    wanted: Option<((u16, u16), Instant)>,
    waiting: bool,
    /// A divider that was moved, to be told once it rests.
    moved: Option<Moved>,
    moving: bool,
}

/// Which pane of which session a divider was moved for, how many cells across or down it is to have, and since when.
#[derive(Clone, Copy)]
struct Moved {
    link: u32,
    pane: u32,
    cols: Option<u16>,
    rows: Option<u16>,
    since: Instant,
}

#[derive(Default)]
struct Group {
    /// The tab of each window of tmux.
    tabs: HashMap<u32, u64>,
    /// The active pane tmux last reported for each window, so a change in tmux moves focus while an unchanged report leaves a local click alone.
    focused_panes: HashMap<u32, Option<PaneId>>,
    active: Option<u32>,
    ended: bool,
}

/// A layout of tmux as the arrangement of the window. A cell of tmux holds panes side by side or one above the other, any
/// number of them; the arrangement of the window splits in two, so the first pane gets the share of its cells over all of the
/// cells there are (the cell between two neighbours is theirs to share).
pub(super) fn node_of(cell: &Cell, pane_of: &dyn Fn(u32) -> PaneId) -> Option<Node> {
    match cell {
        Cell::Pane { id, .. } => Some(Node::Leaf(pane_of(*id))),
        Cell::Split { side_by_side, cells, .. } => chain(cells, *side_by_side, pane_of),
    }
}

fn chain(cells: &[Cell], side_by_side: bool, pane_of: &dyn Fn(u32) -> PaneId) -> Option<Node> {
    let (first, rest) = cells.split_first()?;
    if rest.is_empty() {
        return node_of(first, pane_of);
    }
    let extent = |cell: &Cell| {
        let (cols, rows) = cell.size();
        f32::from(if side_by_side { cols } else { rows })
    };
    let a = extent(first);
    let b = rest.iter().map(extent).sum::<f32>() + (rest.len() - 1) as f32;
    Some(Node::Split {
        axis: if side_by_side { Axis::Columns } else { Axis::Rows },
        ratio: (a / (a + 1.0 + b)).clamp(0.05, 0.95),
        first: Box::new(node_of(first, pane_of)?),
        second: Box::new(chain(rest, side_by_side, pane_of)?),
    })
}

/// The part of an arrangement at `path` (which child to take at each split, from the root down).
fn subtree<'a>(node: &'a Node, path: &[bool]) -> Option<&'a Node> {
    match (node, path.split_first()) {
        (_, None) => Some(node),
        (Node::Split { first, second, .. }, Some((&to_second, rest))) => subtree(if to_second { second } else { first }, rest),
        (Node::Leaf(_), Some(_)) => None,
    }
}

impl Workspace {
    /// The attached session and its window that a tab shows.
    fn tmux_window_of(&self, tab: u64) -> Option<(u32, u32)> {
        self.tmux
            .groups
            .iter()
            .find_map(|(link, group)| group.tabs.iter().find(|(_, id)| **id == tab).map(|(window, _)| (*link, *window)))
    }

    fn tmux_do(&self, link: u32, op: Op) {
        self.session.request(&Request::TmuxDo { link, op });
    }

    /// The panes of an attachment.
    fn tmux_panes_of(&self, link: u32) -> Vec<PaneId> {
        self.panes.keys().copied().filter(|id| matches!(tmuxcc::tmux_pane(*id), Some((of, _)) if of == link)).collect()
    }

    // ---- what tmux tells ----------------------------------------------------------------------------------------------

    /// The session is as this now: the tabs are made to be its windows.
    pub(super) fn tmux_state(&mut self, state: State, window: &mut Window, cx: &mut Context<Self>) {
        let link = state.link;
        if let Some(reason) = state.ended.clone() {
            self.tmux_ended(link, reason, window, cx);
            return;
        }
        let mut group = self.tmux.groups.remove(&link).unwrap_or_default();
        if group.ended {
            self.tmux.groups.insert(link, group);
            return;
        }
        let fresh = group.tabs.is_empty();
        let pane_of = move |pane: u32| tmuxcc::cursio_pane(link, pane);
        let scrollback = self.config.terminal.scrollback;
        let mut shown: HashSet<u32> = HashSet::new();
        let mut kept: HashSet<PaneId> = HashSet::new();
        let mut active_focus_changed = false;
        for win in &state.windows {
            // A pane that a zoom hides is still the session's: it is not let go of.
            kept.extend(win.panes.iter().map(|pane| pane_of(*pane)));
            let Some(layout) = win.layout.as_ref() else { continue };
            let Some(root) = node_of(layout, &pane_of) else { continue };
            shown.insert(win.id);
            for (pane, cols, rows) in layout.panes() {
                let id = pane_of(pane);
                kept.insert(id);
                if !self.panes.contains_key(&id) {
                    let info = PaneInfo {
                        id,
                        pid: 0,
                        cols,
                        rows,
                        scrollback,
                        process: "tmux".into(),
                        cwd: None,
                        title: None,
                        exited: None,
                        status: None,
                        name: None,
                        ports: Vec::new(),
                        parent: None,
                        children: Vec::new(),
                        manager: false,
                        tab: None,
                    };
                    self.attach_pane(&info, window, cx);
                    // The screen is the size tmux gave it, whatever room the pane has.
                    if let Some(made) = self.panes.get(&id) {
                        made.terminal.update(cx, |terminal, _| terminal.fixed = true);
                    }
                }
            }
            let name = tabs::clean_name(&win.name);
            let wanted_focus = win.active_pane.map(pane_of);
            let prev_wanted = group.focused_panes.insert(win.id, wanted_focus).flatten();
            match group.tabs.get(&win.id).and_then(|tab| self.tabs.iter().position(|other| other.id == *tab)) {
                Some(ix) => {
                    let tab = &mut self.tabs[ix];
                    if format!("{:?}", tab.root) != format!("{root:?}") {
                        tab.root = root;
                    }
                    let next_focus = focused_pane_of(&tab.root, tab.focused, prev_wanted, wanted_focus);
                    if tab.focused != next_focus {
                        tab.focused = next_focus;
                        if ix == self.active {
                            active_focus_changed = true;
                        }
                    }
                    if tab.name != name {
                        tab.name = name;
                    }
                }
                None => {
                    let id = self.next_tab;
                    self.next_tab += 1;
                    let focused = wanted_focus.filter(|pane| root.contains(*pane)).unwrap_or_else(|| root.leaves()[0]);
                    // Beside the others of its session, and never before a pinned tab.
                    let last_tmux = group
                        .tabs
                        .values()
                        .filter_map(|tab| self.tabs.iter().position(|other| other.id == *tab))
                        .max();
                    let pinned_flags: Vec<bool> = self.tabs.iter().map(|tab| tab.pinned).collect();
                    let at = insert_tmux_tab_at(&pinned_flags, last_tmux);
                    self.tabs.insert(at, Tab { id, root, focused, name, kept_with: None, pinned: false, zoomed: None });
                    if self.active >= at && !self.tabs.is_empty() && self.tabs.len() > 1 {
                        self.active += 1;
                    }
                    group.tabs.insert(win.id, id);
                }
            }
        }
        // Windows that tmux no longer has.
        let gone: Vec<(u32, u64)> =
            group.tabs.iter().filter(|(win, _)| !shown.contains(win)).map(|(win, tab)| (*win, *tab)).collect();
        for (win, tab) in gone {
            group.tabs.remove(&win);
            group.focused_panes.remove(&win);
            self.tmux_remove_tab(tab, window, cx);
        }
        // And the panes it no longer has.
        for id in self.tmux_panes_of(link) {
            if !kept.contains(&id) {
                self.drop_pane(id, cx);
            }
        }
        // The window in front follows tmux's, when this session is what is in front.
        let in_front = state.active.and_then(|win| group.tabs.get(&win)).copied();
        let moved = group.active != state.active;
        group.active = state.active;
        let mine = |tab: &Tab| group.tabs.values().any(|id| *id == tab.id);
        let in_this = self.tabs.get(self.active).is_some_and(mine);
        let mut switched = false;
        if let Some(tab) = in_front
            && (fresh || (moved && in_this))
            && let Some(ix) = self.tabs.iter().position(|other| other.id == tab)
            && ix != self.active
        {
            self.active = ix;
            self.scroll_to_tab(ix);
            switched = true;
        }
        self.tmux.groups.insert(link, group);
        if (switched || fresh || active_focus_changed) && self.palette.is_none() {
            self.focus_current(window, cx);
        }
        self.touch(cx);
        cx.notify();
    }

    /// A tab that is not asked to be closed but is gone, because tmux says its window is.
    fn tmux_remove_tab(&mut self, tab: u64, window: &mut Window, cx: &mut Context<Self>) {
        if self.tabs.len() == 1 && self.tabs.iter().any(|only| only.id == tab) {
            // The window is not left without a tab.
            let cwd = self.current_directory(cx);
            self.open_tab(cwd, None, window, cx);
        }
        let Some(ix) = self.tabs.iter().position(|other| other.id == tab) else { return };
        self.tabs.remove(ix);
        if ix < self.active || self.active >= self.tabs.len() {
            self.active = self.active.saturating_sub(1).min(self.tabs.len().saturating_sub(1));
        }
        if self.palette.is_none() {
            self.focus_current(window, cx);
        }
    }

    /// tmux says the session is over (it was let go of, or ended): what it said is over the panes for a moment, and then the
    /// tabs are gone.
    fn tmux_ended(&mut self, link: u32, reason: String, window: &mut Window, cx: &mut Context<Self>) {
        let Some(group) = self.tmux.groups.get_mut(&link) else {
            if !reason.is_empty() {
                self.say_here(format!("tmux: {reason}"), true, cx);
            }
            return;
        };
        if group.ended {
            return;
        }
        group.ended = true;
        let said = if reason.is_empty() { "The tmux session is over.".to_string() } else { format!("The tmux session is over: {reason}") };
        for id in self.tmux_panes_of(link) {
            self.say_for(id, said.clone(), true, LINGER, cx);
        }
        cx.spawn_in(window, async move |this, cx| {
            cx.background_executor().timer(LINGER).await;
            let _ = this.update_in(cx, |this, window, cx| this.tmux_forget(link, window, cx));
        })
        .detach();
        cx.notify();
    }

    fn tmux_forget(&mut self, link: u32, window: &mut Window, cx: &mut Context<Self>) {
        let Some(group) = self.tmux.groups.remove(&link) else { return };
        for tab in group.tabs.into_values() {
            self.tmux_remove_tab(tab, window, cx);
        }
        for id in self.tmux_panes_of(link) {
            self.drop_pane(id, cx);
        }
        self.touch(cx);
        cx.notify();
    }

    /// The server answered something that is not a state: the sessions it found, that it did attach, or what it refused.
    pub(super) fn tmux_sessions(&mut self, rows: Vec<SessionRow>, window: &mut Window, cx: &mut Context<Self>) {
        self.tmux.asked = self.tmux.asked.saturating_sub(1);
        if !std::mem::take(&mut self.tmux.listing) {
            return;
        }
        if rows.is_empty() {
            self.say_here("There is no tmux session to attach to on this computer. Start one with `tmux new -s NAME`.".into(), true, cx);
            return;
        }
        self.tmux.sessions = rows;
        self.tmux.listed = Some(Instant::now() + LISTED_FOR);
        self.open_one("tmux", window, cx);
    }

    pub(super) fn tmux_attached(&mut self) {
        self.tmux.asked = self.tmux.asked.saturating_sub(1);
    }

    /// A reconnect found a new server: the old server's tmux links are no longer there.
    pub(super) fn tmux_reset(&mut self, cx: &mut Context<Self>) {
        self.tmux.groups.clear();
        self.tmux.asked = 0;
        self.tmux.listing = false;
        self.tmux.sent = None;
        self.tmux.confirm.forget();
        cx.notify();
    }

    pub(super) fn tmux_problem(&mut self, message: String, cx: &mut Context<Self>) {
        if message.starts_with("tmux:") {
            self.say_here(message, true, cx);
        } else if self.tmux.asked > 0 {
            self.tmux.asked -= 1;
            self.tmux.listing = false;
            self.say_here(format!("tmux: {message}"), true, cx);
        }
    }

    // ---- what is picked ---------------------------------------------------------------------------------------------

    /// The rows of the one search for tmux: the way in, the way in on another server of tmux, the sessions that were listed
    /// and, with a session in front, the way out.
    pub(super) fn tmux_entries(&self) -> Vec<Entry> {
        let mut rows = vec![Entry::tmux_attach(), Entry::tmux_socket()];
        if self.tmux.listed.is_some_and(|until| Instant::now() < until) {
            rows.extend(self.tmux.sessions.iter().map(|row| Entry::tmux_session(&row.name, row.windows, row.attached)));
        }
        if self.tabs.get(self.active).is_some_and(|tab| self.tmux_window_of(tab.id).is_some()) {
            rows.push(Entry::tmux_detach());
        }
        rows
    }

    /// A row was picked: the list of sessions is asked for, or the one that was named is attached.
    pub(super) fn tmux_pick(&mut self, name: String, cx: &mut Context<Self>) {
        if name.is_empty() {
            self.tmux_list();
        } else {
            self.tmux_attach(&name, cx);
        }
    }

    fn tmux_list(&mut self) {
        self.tmux.listing = true;
        self.tmux.asked += 1;
        self.session.request(&Request::TmuxSessions { socket: self.tmux.socket.clone() });
    }

    /// How much room the panes have, in cells, and how big a cell is.
    fn tmux_room(&self, cx: &gpui_kit::App) -> (u16, u16, u16, u16) {
        let (cell_w, cell_h) = self.focused_pane().map(|pane| pane.terminal.read(cx).cell()).unwrap_or((8.0, 17.0));
        let rects: Vec<layout::Rect> = self.layout.panes.iter().map(|(_, rect)| *rect).collect();
        let (cols, rows) = if rects.is_empty() {
            (100, 30)
        } else {
            let left = rects.iter().map(|rect| rect.x).fold(f32::MAX, f32::min);
            let top = rects.iter().map(|rect| rect.y).fold(f32::MAX, f32::min);
            let right = rects.iter().map(|rect| rect.right()).fold(0.0, f32::max);
            let bottom = rects.iter().map(|rect| rect.bottom()).fold(0.0, f32::max);
            (cells(right - left, cell_w, 1), cells(bottom - top, cell_h, 0))
        };
        (cols, rows, cell_w as u16, cell_h as u16)
    }

    fn tmux_attach(&mut self, name: &str, cx: &mut Context<Self>) {
        let (cols, rows, cell_w, cell_h) = self.tmux_room(cx);
        self.tmux.sent = Some((cols, rows));
        self.tmux.asked += 1;
        self.tmux.listed = None;
        let ask = Attach {
            target: Some(name.to_string()),
            socket: self.tmux.socket.clone(),
            cols,
            rows,
            cell_w,
            cell_h,
            scrollback: self.config.terminal.scrollback,
        };
        self.session.request(&Request::Tmux(ask));
    }

    /// Lets go of the session of the tab in front; it goes on where it is.
    pub(super) fn tmux_detach(&mut self) {
        let Some(tab) = self.tabs.get(self.active) else { return };
        if let Some((link, _)) = self.tmux_window_of(tab.id) {
            self.tmux_do(link, Op::Detach);
        }
    }

    /// The server of tmux is named, as `tmux -L` does, before the sessions are listed.
    pub(super) fn tmux_ask_socket(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let ask = Ask {
            what: "tmux-socket",
            state: String::new(),
            hint: "The name of the tmux server (tmux -L NAME). Leave it empty for the default one, and press Enter.".into(),
            preset: self.tmux.socket.clone().unwrap_or_default(),
        };
        let theme = self.theme;
        let palette = cx.new(|cx| Palette::asking(ask, theme, window, cx));
        self.show_palette(palette, window, cx);
    }

    pub(super) fn tmux_socket_named(&mut self, text: String) {
        let name = text.trim();
        self.tmux.socket = (!name.is_empty()).then(|| name.to_string());
        self.tmux_list();
    }

    // ---- what is done in the tabs ------------------------------------------------------------------------------------

    /// cmd-t with a tab of tmux in front is a new window of tmux.
    pub(super) fn tmux_new_window(&mut self) -> bool {
        let Some(tab) = self.tabs.get(self.active) else { return false };
        let Some((link, _)) = self.tmux_window_of(tab.id) else { return false };
        self.tmux_do(link, Op::NewWindow { cwd: None });
        true
    }

    /// A split of a pane of tmux is a split of tmux's.
    pub(super) fn tmux_split(&mut self, axis: Axis) -> bool {
        let Some(tab) = self.tabs.get(self.active) else { return false };
        let Some((link, pane)) = tmuxcc::tmux_pane(tab.focused) else { return false };
        self.tmux_do(link, Op::Split { pane, side_by_side: axis == Axis::Columns, cwd: None });
        true
    }

    /// Closing the pane of tmux is `kill-pane`; the only pane of a window is the window.
    pub(super) fn tmux_close_pane(&mut self, id: PaneId, repeated: bool, cx: &mut Context<Self>) -> bool {
        let Some((link, pane)) = tmuxcc::tmux_pane(id) else { return false };
        let alone = self.tabs.iter().position(|tab| tab.root.contains(id)).filter(|ix| self.tabs[*ix].root.leaves().len() == 1);
        match alone {
            Some(ix) => return self.tmux_close_tab(ix, repeated, cx),
            None => self.tmux_do(link, Op::KillPane { pane }),
        }
        true
    }

    /// Closing the tab of a window of tmux is `kill-window`, after a second ask when it has several panes; the last tab of a
    /// session lets go of it, and never ends it.
    pub(super) fn tmux_close_tab(&mut self, ix: usize, repeated: bool, cx: &mut Context<Self>) -> bool {
        let Some(tab) = self.tabs.get(ix) else { return false };
        let Some((link, window)) = self.tmux_window_of(tab.id) else { return false };
        let (id, panes) = (tab.id, tab.root.leaves().len());
        // A session that is over has tabs that are only to go.
        if self.tmux.groups.get(&link).is_none_or(|group| group.ended) {
            return false;
        }
        let windows = self.tmux.groups.get(&link).map_or(0, |group| group.tabs.len());
        if windows <= 1 {
            self.tmux_do(link, Op::Detach);
            return true;
        }
        if closing_window_asks(panes, &mut self.tmux.confirm, id, Instant::now(), repeated) {
            self.say_here(format!("Close the tmux window with its {panes} panes? Close it again to confirm"), false, cx);
            return true;
        }
        self.tmux.confirm.forget();
        self.tmux_do(link, Op::KillWindow { window });
        true
    }

    // ---- the room ------------------------------------------------------------------------------------------------------

    /// The panes have this area, as the window was drawn: tmux is told how many cells that is, once it has stayed the same for
    /// a moment (a window that is being dragged larger is not followed cell by cell).
    pub(super) fn tmux_area(&mut self, area: layout::Rect, cx: &mut Context<Self>) {
        if self.tmux.groups.is_empty() {
            return;
        }
        let Some((cell_w, cell_h)) = self.focused_pane().map(|pane| pane.terminal.read(cx).cell()) else { return };
        let size = (cells(area.w, cell_w, 1), cells(area.h, cell_h, 0));
        if self.tmux.wanted.map(|(wanted, _)| wanted) != Some(size) {
            self.tmux.wanted = Some((size, Instant::now()));
        }
        if self.tmux.sent != Some(size) && !self.tmux.waiting {
            self.tmux.waiting = true;
            cx.spawn(async move |this, cx| {
                cx.background_executor().timer(SETTLE).await;
                let _ = this.update(cx, |this, cx| this.tmux_settled(cx));
            })
            .detach();
        }
    }

    fn tmux_settled(&mut self, cx: &mut Context<Self>) {
        self.tmux.waiting = false;
        let Some((size, since)) = self.tmux.wanted else { return };
        if self.tmux.sent == Some(size) {
            return;
        }
        if since.elapsed() < SETTLE {
            self.tmux.waiting = true;
            cx.spawn(async move |this, cx| {
                cx.background_executor().timer(SETTLE).await;
                let _ = this.update(cx, |this, cx| this.tmux_settled(cx));
            })
            .detach();
            return;
        }
        self.tmux.sent = Some(size);
        let links: Vec<u32> = self.tmux.groups.iter().filter(|(_, group)| !group.ended).map(|(link, _)| *link).collect();
        for link in links {
            self.tmux_do(link, Op::Size { cols: size.0, rows: size.1 });
        }
    }

    /// A divider of a tab of tmux was moved to `ratio` of `parent`: the pane next to it in the half that comes first is to have
    /// that many cells, and tmux is told when the divider rests (it lays out again, and what it says is what is shown).
    pub(super) fn tmux_dragged(&mut self, path: &[bool], axis: Axis, parent: layout::Rect, ratio: f32, cx: &mut Context<Self>) {
        let Some(tab) = self.tabs.get(self.active) else { return };
        let Some((link, _)) = self.tmux_window_of(tab.id) else { return };
        let Some(next_to) = subtree(&tab.root, path).and_then(|split| match split {
            Node::Split { first, .. } => first.leaves().last().copied(),
            Node::Leaf(_) => None,
        }) else {
            return;
        };
        let Some((_, pane)) = tmuxcc::tmux_pane(next_to) else { return };
        let Some((cell_w, cell_h)) = self.focused_pane().map(|pane| pane.terminal.read(cx).cell()) else { return };
        let (cols, rows) = match axis {
            Axis::Columns => (Some(cells(parent.w * ratio, cell_w, 0)), None),
            Axis::Rows => (None, Some(cells(parent.h * ratio, cell_h, 0))),
        };
        self.tmux.moved = Some(Moved { link, pane, cols, rows, since: Instant::now() });
        if self.tmux.moving {
            return;
        }
        self.tmux.moving = true;
        cx.spawn(async move |this, cx| {
            loop {
                cx.background_executor().timer(SETTLE).await;
                let Ok(done) = this.update(cx, |this, _| this.tmux_rested()) else { break };
                if done {
                    break;
                }
            }
        })
        .detach();
    }

    /// Whether the divider has rested, and tmux was told.
    fn tmux_rested(&mut self) -> bool {
        let Some(Moved { link, pane, cols, rows, since }) = self.tmux.moved else {
            self.tmux.moving = false;
            return true;
        };
        if since.elapsed() < SETTLE {
            return false;
        }
        self.tmux.moved = None;
        self.tmux.moving = false;
        self.tmux_do(link, Op::Resize { pane, cols, rows });
        true
    }
}

/// Whether closing a tmux window with `panes` panes asks first instead of killing it at once.
fn closing_window_asks(panes: usize, confirm: &mut confirm::Confirm<u64>, id: u64, now: Instant, repeated: bool) -> bool {
    panes > 1 && !confirm.press(id, now, repeated)
}

/// How many cells of `size` points fit in `room`, less `spare` (a cell the window keeps to itself, so that what tmux lays out
/// is never wider than the panes).
fn cells(room: f32, size: f32, spare: i64) -> u16 {
    (((room / size.max(1.0)).floor() as i64) - spare).clamp(2, 1000) as u16
}

fn focused_pane_of(root: &Node, current_focused: PaneId, prev_wanted: Option<PaneId>, wanted_focus: Option<PaneId>) -> PaneId {
    if prev_wanted != wanted_focus
        && let Some(wanted) = wanted_focus.filter(|pane| root.contains(*pane))
    {
        return wanted;
    }
    if !root.contains(current_focused) {
        wanted_focus.filter(|pane| root.contains(*pane)).unwrap_or_else(|| root.leaves()[0])
    } else {
        current_focused
    }
}

fn insert_tmux_tab_at(pinned_flags: &[bool], last_tmux: Option<usize>) -> usize {
    let after_pinned = pinned_flags.iter().take_while(|&&pinned| pinned).count();
    last_tmux.map_or(pinned_flags.len(), |ix| (ix + 1).max(after_pinned))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn pane_of(pane: u32) -> PaneId {
        100 + pane
    }

    #[test]
    fn closing_a_multi_pane_tmux_window_waits_for_the_question_to_be_read() {
        let mut confirm = confirm::Confirm::default();
        let t0 = Instant::now();
        assert!(!closing_window_asks(1, &mut confirm, 7, t0, false), "a single-pane window closes at once");
        assert!(closing_window_asks(2, &mut confirm, 7, t0, false), "first press asks");
        assert!(closing_window_asks(2, &mut confirm, 7, t0 + Duration::from_millis(20), false), "key repeat does not confirm");
        assert!(closing_window_asks(2, &mut confirm, 7, t0 + Duration::from_secs(1), true), "second click of a double click does not confirm");
        assert!(!closing_window_asks(2, &mut confirm, 7, t0 + Duration::from_secs(2), false), "a deliberate second press confirms");
    }

    #[test]
    fn the_cells_of_a_layout_become_splits_with_the_shares_they_have() {
        // Two panes side by side, the second split in two, one above the other.
        let layout = tmuxcc::parse_cells("80x24,0,0{40x24,0,0,0,39x24,41,0[39x12,41,0,1,39x11,41,13,2]}").expect("a layout");
        let node = node_of(&layout, &pane_of).expect("a node");
        assert_eq!(node.leaves(), vec![100, 101, 102]);
        let Node::Split { axis, ratio, first, second } = &node else { panic!("a split") };
        assert_eq!(*axis, Axis::Columns);
        assert!((ratio - 40.0 / 80.0).abs() < 0.01, "{ratio}");
        assert!(matches!(**first, Node::Leaf(100)));
        let Node::Split { axis, ratio, .. } = &**second else { panic!("the second is a split") };
        assert_eq!(*axis, Axis::Rows);
        assert!((ratio - 12.0 / 24.0).abs() < 0.01, "{ratio}");

        // Three side by side: the first has its share of the three, and the other two share what is left.
        let three = tmuxcc::parse_cells("100x10,0,0{30x10,0,0,0,30x10,31,0,1,38x10,62,0,2}").expect("a layout");
        let node = node_of(&three, &pane_of).expect("a node");
        let Node::Split { ratio, second, .. } = &node else { panic!("a split") };
        assert!((ratio - 0.30).abs() < 0.01, "{ratio}");
        let Node::Split { ratio, .. } = &**second else { panic!("a split") };
        assert!((ratio - 30.0 / 69.0).abs() < 0.01, "{ratio}");
    }

    #[test]
    fn a_divider_is_found_by_the_way_to_it() {
        let layout = tmuxcc::parse_cells("100x10,0,0{30x10,0,0,0,30x10,31,0,1,38x10,62,0,2}").expect("a layout");
        let node = node_of(&layout, &pane_of).expect("a node");
        assert_eq!(subtree(&node, &[]).map(|part| part.leaves().len()), Some(3));
        assert_eq!(subtree(&node, &[true]).map(|part| part.leaves().len()), Some(2));
        assert!(subtree(&node, &[false, true]).is_none(), "a pane has nothing below it");
    }

    #[test]
    fn room_is_counted_in_cells_and_a_cell_is_kept_back() {
        assert_eq!(cells(800.0, 8.0, 1), 99);
        assert_eq!(cells(800.0, 8.0, 0), 100);
        assert_eq!(cells(3.0, 8.0, 1), 2, "never fewer than two");
    }

    #[test]
    fn tmux_focus_follows_active_pane_change_and_new_tabs_insert_after_pinned() {
        let leaf_a = pane_of(10);
        let leaf_b = pane_of(20);
        let root = Node::Split {
            axis: Axis::Columns,
            ratio: 0.5,
            first: Box::new(Node::Leaf(leaf_a)),
            second: Box::new(Node::Leaf(leaf_b)),
        };
        assert_eq!(
            focused_pane_of(&root, leaf_a, Some(leaf_a), Some(leaf_b)),
            leaf_b,
            "select-pane in tmux moves the tab's focused pane"
        );
        assert_eq!(
            focused_pane_of(&root, leaf_b, Some(leaf_a), Some(leaf_a)),
            leaf_b,
            "an unchanged tmux active_pane does not clobber a local pane click"
        );
        assert_eq!(
            insert_tmux_tab_at(&[true, true, false], Some(0)),
            2,
            "a new unpinned tmux tab after a pinned tmux tab at 0 must still go after all leading pinned tabs"
        );
        assert_eq!(insert_tmux_tab_at(&[true, false, false], Some(1)), 2);
        assert_eq!(insert_tmux_tab_at(&[true, false], None), 2);
    }
}
