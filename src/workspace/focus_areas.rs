//! F6 moves the keyboard between the AREAS of the window (`build99`, t2) and the arrow keys walk the list of the tabs when it has the keyboard
//! (t3). The areas are the list of the tabs (when the tabs are in the sidebar), the Sessions (the panel at the left), the panes (the pane that has
//! the keyboard in the tab in front) and the panel at the right (the files or the changes), taken in the order the window shows them, from left to
//! right. Shift-F6 goes the other way, and both go round the ends. An area that is not drawn is passed over: a panel that is shut, a list that the
//! eye leaves the tab in front out of. A terminal keeps F6 for the
//! program in it (htop, mc), so while the keyboard is in a Terminal pane the keys are Alt-F6 and Shift-Alt-F6 (`keymap::table`); everywhere
//! else, the Thread's field included, they are F6 and Shift-F6.
//!
//! The area that got the keyboard shows a RING round it, in the colour of the keyboard's focus (`design::focus_ring`), for `HOLD` where motion is
//! wanted (it fades out over the end of that) and, where it is not (reduced motion, a scripted run), until the next key or the pointer moves: a
//! person who asked for no motion still sees where the keyboard went, and a picture of the window does not depend on how long a script took.
//! A script knows it as `focus-ring-rail`, `-sessions`, `-panes` and `-files`.
//!
//! The list of the tabs keeps ONE stop of the Tab key, the row of the tab in front (it had it before F6); the arrow keys move a PICK over the
//! rows from there (`Areas::pick`), drawn as the same ring on the row, and Return opens the tab that is picked and takes the keyboard into its
//! pane, Escape gives the keyboard back to the pane. The walk goes on from the last tab into the word of the list's last group, `Earlier`
//! (`Areas::earlier`): Return on it opens or closes the group, and Down on the open word puts the keyboard in the rows of its body, the Sessions list with the keys of
//! its own (`sessions_list_key`). ⌥⌘S opens the group and puts the keyboard in its FILTER; Escape there gives it back to the word (what was typed stays), a second
//! Escape on the open word folds the group, and a third gives the keyboard to the pane (`design61_sessions_one_column`, s3). The body is a part of the list's area
//! for F6: the keyboard in it is in the Rail.

use super::*;
use crate::design;
use crate::layout::Rect;
use crate::sidebar as model;
use std::cell::Cell;
use std::time::Duration;

/// The areas of the window that the keyboard is moved between, in the order that the window shows them.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Area {
    /// The list of the tabs, where the tabs are in the sidebar.
    Rail,
    /// The sessions of the project: the panel at the left.
    Sessions,
    /// The pane that has the keyboard in the tab in front.
    Panes,
    /// The panel at the right: the files or the changes.
    Files,
}

impl Area {
    /// What a script calls the ring of this area (`focus-ring-rail`).
    pub(super) fn slug(self) -> &'static str {
        match self {
            Area::Rail => "rail",
            Area::Sessions => "sessions",
            Area::Panes => "panes",
            Area::Files => "files",
        }
    }
}

/// The area `delta` places on from `here` among those that are `shown` (in the order of the window), round the ends. A keyboard that is in none of
/// them (a sheet has it, the palette) starts from the panes, which is where it comes back to.
pub(super) fn step(shown: &[Area], here: Option<Area>, delta: isize) -> Option<Area> {
    if shown.is_empty() {
        return None;
    }
    let from = here
        .and_then(|area| shown.iter().position(|shown| *shown == area))
        .or_else(|| shown.iter().position(|shown| *shown == Area::Panes))
        .unwrap_or(0);
    Some(shown[(from as isize + delta).rem_euclid(shown.len() as isize) as usize])
}

/// How long the ring stays where motion is wanted: the first part clear, the end a fade.
const HOLD: Duration = Duration::from_millis(1200);
/// How clear the ring is when `done` of `HOLD` has passed: clear for the first two thirds, then it fades out.
fn clearness(done: f32) -> f32 {
    ((1.0 - done) / 0.35).clamp(0.0, 1.0)
}

/// The ring that says where the keyboard was just moved to.
#[derive(Clone, Copy)]
struct Ring {
    area: Area,
    /// Which move it is, to tell one ring's fade from the one before.
    serial: u64,
}

/// What the window keeps of the areas.
#[derive(Default)]
pub(super) struct Areas {
    ring: Option<Ring>,
    moves: u64,
    /// The end of a ring that fades: it is taken away then.
    timer: Option<Task<()>>,
    /// The tab (by id) that the arrow keys picked in the list of the tabs, while the list has the keyboard.
    pick: Option<u64>,
    /// The row of another computer that the arrow keys picked (that computer's place among the chips and the tab's number in its window), when more
    /// than one computer is open: the keys walk every row of the list as it is drawn (b900). No tab of this window is picked while one is.
    far_pick: Option<(usize, u64)>,
    /// The tab whose row the list was last scrolled to for a pick, so that a list the person scrolled is left where it is.
    pub(super) shown_pick: Cell<Option<u64>>,
    /// The row of the list's last group, `Earlier`, that the arrow keys picked, as its place among the rows of the group
    /// (`sidebar::earlier_rows`): the keys walk on from the last tab into it. No tab is picked while one of its rows is.
    earlier: Option<usize>,
    /// The row of that group the list was last scrolled to for a pick.
    pub(super) shown_earlier: Cell<Option<usize>>,
}

impl Areas {
    /// The tab (by id) that an arrow key picked in the list of the tabs, while the list has the keyboard.
    pub(super) fn pick(&self) -> Option<u64> {
        self.pick
    }

    /// The place, among the rows of the group `Earlier`, of the row that an arrow key picked.
    pub(super) fn earlier(&self) -> Option<usize> {
        self.earlier
    }

    /// The row of another computer that an arrow key picked: that computer's place among the chips, and the tab's number in its window.
    pub(super) fn far_pick(&self) -> Option<(usize, u64)> {
        self.far_pick
    }

    /// What the list's last scroll to a pick is told by, for a tab or a row of another computer alike: a number of the tab's, or one of the row's
    /// that no tab has (its top bit is set).
    pub(super) fn picked_key(&self) -> Option<u64> {
        self.far_pick.map(|(computer, tab)| (1 << 62) | ((computer as u64) << 32) | (tab & 0xffff_ffff)).or(self.pick)
    }

    /// Picks the row of the group `Earlier` at this place.
    pub(super) fn pick_earlier(&mut self, place: usize) {
        self.pick = None;
        self.far_pick = None;
        self.earlier = Some(place);
    }

    /// Lets go of whatever the arrow keys picked in the list.
    pub(super) fn let_go(&mut self) {
        self.pick = None;
        self.far_pick = None;
        self.earlier = None;
    }
}

impl Workspace {
    // ---- which areas are drawn, and which has the keyboard ----------------------------------------------------------------------------------

    /// The areas that are drawn now, from left to right: none where no tab is open.
    pub(super) fn areas_shown(&self, window: &Window, cx: &gpui_kit::App) -> Vec<Area> {
        if self.tabs.is_empty() {
            return Vec::new();
        }
        let width = f32::from(crate::scale::viewport(window).width);
        let (sessions_width, files_width) = self.files.drawn.get();
        let mut shown = Vec::new();
        // The row of the tab in front is what the keyboard is given to: a tab that the eye leaves out of the list has none.
        // A list that hides is an area too: F6 brings its drawer (`go_to_area`).
        // The list stands first from the left where it stands at the left, and last where it stands at the right (`tabs_side`): the areas are in the
        // order they are on the screen, which is the order F6 goes along.
        let rail = (self.side_width(width) > 0.0 || self.list_hides(width)) && self.front_is_listed(cx);
        if rail && !self.list_at_right() {
            shown.push(Area::Rail);
        }
        // A panel that says only `Open a folder` has nothing that the keyboard can stand on: the stop of the sessions' list and the tree and the
        // field of the files are drawn where there is a folder (`files.tree`), and a keyboard given to a stop that no element holds hears no key at
        // all, F6 among them. Such a panel is passed over as one that is shut.
        let folder = self.files.tree.is_some();
        // The panel that fills the window (`files_fill.rs`) has the Sessions and the panes under it: the keyboard is not taken to what is not seen.
        let filling = files_width > 0.0 && self.files.fills;
        if sessions_width > 0.0 && folder && !filling {
            shown.push(Area::Sessions);
        }
        // A plugin's page keeps its own keyboard. The changes hold the keyboard by the handle of the card's body in every state of it
        // (`changes_list_is_drawn`), so they are an area with no folder too.
        let files = files_width > 0.0 && self.files.card.view != card::View::Plugin && (folder || self.files.card.view == card::View::Changes);
        // The files and the changes stand at the left of the panes where the list is at the right (`tabs_side::FilesAt`): they are first from the left then, after the sessions.
        let files_first = self.files.at.get().left();
        if files && files_first {
            shown.push(Area::Files);
        }
        if !filling {
            shown.push(Area::Panes);
        }
        if files && !files_first {
            shown.push(Area::Files);
        }
        if rail && self.list_at_right() {
            shown.push(Area::Rail);
        }
        shown
    }

    /// Whether the list of the tabs has the keyboard: the stop of the row of the tab in front is what holds it, or the word of the group `Earlier`, which the Escape of
    /// the open group's filter puts it on (`session_filter_to_list`): that word is drawn however far the list is scrolled, and the row of a tab far above it is not.
    pub(super) fn rail_has_keys(&self, window: &Window, cx: &gpui_kit::App) -> bool {
        self.card_stop_handle(&format!("side-tab-{}", self.active), cx).is_focused(window) || self.earlier_stop(cx).is_focused(window)
    }

    /// The area that has the keyboard, by the contexts of the keys along its path (the two panels name themselves, `dock_card` and the
    /// section) and the stop of the list; anything else, the Thread's field and the program of a Terminal among it, is the panes.
    pub(super) fn area_with_keyboard(&self, window: &Window, cx: &gpui_kit::App) -> Area {
        let stack = window.context_stack();
        if stack.iter().any(|context| context.contains("SessionsBody")) {
            // The rows of the open group `Earlier` stand in the list of the tabs: F6 goes on from the list.
            Area::Rail
        } else if stack.iter().any(|context| context.contains("SessionsPanel")) {
            Area::Sessions
        } else if stack.iter().any(|context| context.contains("FilesPanel")) {
            Area::Files
        } else if self.rail_has_keys(window, cx) {
            Area::Rail
        } else {
            Area::Panes
        }
    }

    // ---- the move ----------------------------------------------------------------------------------------------------------------------------

    pub(super) fn on_focus_next_area(&mut self, _: &FocusNextArea, window: &mut Window, cx: &mut Context<Self>) {
        self.move_to_area(1, window, cx);
    }

    pub(super) fn on_focus_previous_area(&mut self, _: &FocusPreviousArea, window: &mut Window, cx: &mut Context<Self>) {
        self.move_to_area(-1, window, cx);
    }

    /// The keyboard goes to the next (`delta` 1) or the previous area, with a ring round it.
    pub(super) fn move_to_area(&mut self, delta: isize, window: &mut Window, cx: &mut Context<Self>) {
        // The overview takes all the room: there are no areas to go between while it is up.
        if self.overview.is_some() {
            return;
        }
        let shown = self.areas_shown(window, cx);
        let here = Some(self.area_with_keyboard(window, cx));
        let Some(next) = step(&shown, here, delta) else { return };
        self.go_to_area(next, window, cx);
        self.areas.moves += 1;
        self.areas.ring = Some(Ring { area: next, serial: self.areas.moves });
        self.areas.timer = widgets::moves().then(|| {
            let serial = self.areas.moves;
            cx.spawn(async move |this, cx| {
                cx.background_executor().timer(HOLD).await;
                this.update(cx, |this, cx| {
                    if this.areas.ring.is_some_and(|ring| ring.serial == serial) {
                        this.areas.ring = None;
                        cx.notify();
                    }
                })
                .ok();
            })
        });
        cx.notify();
    }

    /// Gives the keyboard to an area, the way each has of taking it (the ones the keys of the panels use).
    fn go_to_area(&mut self, area: Area, window: &mut Window, cx: &mut Context<Self>) {
        if area != Area::Rail {
            self.areas.let_go();
            // The drawer of a hidden list has done its work when the keyboard goes to another area.
            self.put_the_drawer_away(cx);
        }
        match area {
            Area::Rail => {
                self.areas.let_go();
                // A hidden list comes as its drawer, which draws the stop that the keyboard is given to.
                if self.list_hides(f32::from(crate::scale::viewport(window).width)) {
                    self.bring_the_drawer(cx);
                }
                let stop = self.card_stop_handle(&format!("side-tab-{}", self.active), cx);
                window.focus(&stop, cx);
            }
            Area::Sessions => self.focus_sessions_panel(window, cx),
            Area::Panes => self.focus_current(window, cx),
            // The page that is shown stays: the files take it, or the changes.
            Area::Files if self.files.card.view == card::View::Changes => self.focus_changes_panel(window, cx),
            Area::Files => self.focus_files_panel(window, cx),
        }
    }

    // ---- the ring ----------------------------------------------------------------------------------------------------------------------------

    /// Looked at in each frame before it is drawn: a ring goes when the pointer is used (the keyboard is not what moved things any more),
    /// and a pick in the list of the tabs goes when the list has not the keyboard.
    pub(super) fn focus_areas_tend(&mut self, window: &Window, cx: &gpui_kit::App) {
        if self.areas.ring.is_some() && !window.last_input_was_keyboard() {
            self.areas.ring = None;
            self.areas.timer = None;
        }
        if (self.areas.pick.is_some() || self.areas.far_pick.is_some() || self.areas.earlier.is_some()) && !self.rail_has_keys(window, cx) {
            self.areas.let_go();
        }
    }

    /// A key typed takes the ring away: it said where the keyboard went, and the key is typed there. F6 itself (the keys that move) does not.
    pub(super) fn focus_ring_key(&mut self, event: &KeyDownEvent, cx: &mut Context<Self>) {
        if self.areas.ring.is_some() && event.keystroke.key != "f6" {
            self.areas.ring = None;
            self.areas.timer = None;
            cx.notify();
        }
    }

    /// The ring round the area that got the keyboard, over the window: one box where the area is (`panes` are where the panes of the tab in
    /// front are, `focused` the one with the keyboard), named `focus-ring-AREA`. Nothing when there is no ring.
    pub(super) fn render_focus_ring(&self, panes: &[(PaneId, Rect)], focused: PaneId, window: &Window) -> Option<gpui_kit::AnyElement> {
        let ring = self.areas.ring?;
        let viewport = crate::scale::viewport(window);
        let (width, height) = (f32::from(viewport.width), f32::from(viewport.height));
        let edges = self.list_edges(width);
        let (sessions_width, files_width) = self.files.drawn.get();
        // The cards begin under the bar, or at the window's top edge in a window in one row (`one_row.rs`).
        let top = self.cards_top(width);
        let cards = super::tabs_side::room((width, self.cards_height(height)), edges, top, (sessions_width, files_width), self.margins(width), self.files.at.get());
        // The list's first row is the bar's, as tall as the bar in the look now (`bar_row`, design22); the list in the layout has the chip's row under it (`sidebar::CHIP_ROW`), and the
        // ring is round the rows of the tabs that the keys walk, under both.
        let (top, chip) = (bar_row(), self.list_chip_row(width));
        // The limits of the agents that have told stand over the foot (b2837, `list_limits.rs`): the ring ends over them as the rows do.
        let column = (height - top - chip - sidebar::FOOT - list_limits::height(self.list_limit_lines().len())).max(0.0);
        let list = self.list_width(width);
        let rect = match ring.area {
            // The column of the tabs, or the drawer of a hidden list while it is up: at the edge the list stands at (`tabs_side`).
            Area::Rail if self.list_at_right() => Rect::new(width - list, top + chip, list, column),
            Area::Rail => Rect::new(0.0, top + chip, list, column),
            Area::Sessions => cards.sessions?,
            Area::Panes => panes.iter().find(|(id, _)| *id == focused).map(|(_, rect)| *rect)?,
            Area::Files => cards.files?,
        };
        if rect.w <= 0.0 || rect.h <= 0.0 {
            return None;
        }
        let theme = self.theme;
        let radius = if ring.area == Area::Panes || sessions_width > 0.0 || ring.area == Area::Files { CARD_RADIUS } else { design::R_CONTROL };
        // The ring is as round as the card it is round: every card is round at all four corners (`one_surface.rs`).
        let boxed = probe::named(
            div()
                .absolute()
                .left(px(rect.x))
                .top(px(rect.y))
                .w(px(rect.w))
                .h(px(rect.h))
                .rounded(px(radius))
                .shadow(design::focus_ring(&theme)),
            move || format!("focus-ring-{}", ring.area.slug()),
        );
        Some(widgets::eased(widgets::moves(), boxed, ("focus-ring", ring.serial), HOLD, move |boxed: gpui_kit::Div, done| {
            boxed.opacity(clearness(done))
        }))
    }

    // ---- the list of the tabs ------------------------------------------------------------------------------------------------------------------

    /// The tab that the list of the tabs has picked while it has the keyboard: the tab in front until an arrow key picks another.
    pub(super) fn rail_pick(&self, window: &Window, cx: &gpui_kit::App) -> Option<u64> {
        if !self.rail_has_keys(window, cx) || self.areas.earlier.is_some() || self.areas.far_pick.is_some() {
            return None;
        }
        let front = self.tabs.get(self.active)?.id;
        Some(self.areas.pick.filter(|id| self.tabs.iter().any(|tab| tab.id == *id)).unwrap_or(front))
    }

    /// Whether the row of this tab is drawn with the ring of the keyboard: the list has the keyboard, a key put it there, and the tab is the pick.
    pub(super) fn rail_ring_on(&self, tab: u64, window: &Window, cx: &gpui_kit::App) -> bool {
        window.last_input_was_keyboard() && self.rail_pick(window, cx) == Some(tab)
    }

    /// Whether the row of another computer is drawn with the ring of the keyboard: the list has the keyboard, a key put it there, and the row is the pick.
    pub(super) fn rail_far_ring_on(&self, computer: usize, tab: u64, window: &Window, cx: &gpui_kit::App) -> bool {
        window.last_input_was_keyboard() && self.areas.far_pick == Some((computer, tab)) && self.rail_has_keys(window, cx)
    }

    /// The row of the tab in front, made the one stop of the Tab key that the list of the tabs has, and the place the keys of the list are heard
    /// at: what `controls::key_stop` does, but the ring is the pick's (`rail_ring_on`), which is another row when an arrow key moved it.
    pub(super) fn rail_stop(&self, body: Stateful<gpui_kit::Div>, focus: &FocusHandle, ix: usize, cx: &mut Context<Self>) -> Stateful<gpui_kit::Div> {
        body.track_focus(focus)
            .tab_stop(true)
            .key_context(controls::stop_context(SharedString::from(format!("side-tab-{ix}"))))
            // A press of the pointer does not move the keyboard to the list.
            .on_mouse_down(MouseButton::Left, |_, window, _| window.prevent_default())
            .on_key_down(cx.listener(|this, event: &KeyDownEvent, window, cx| this.rail_key(event, window, cx)))
    }

    /// What the list of the tabs does with a key while it has the keyboard: Up, Down, Home and End move the pick (round the ends, as the other
    /// lists do, and stopping at an end for a key that is held) over the tabs and then over the rows of the group `Earlier`, PageUp and PageDown go ten rows and stop at the ends, a typed
    /// letter picks the next tab whose name begins with it, Return and Space
    /// open the picked tab and give the keyboard to its pane (on a row of `Earlier` they do what a press on it does), Escape gives the keyboard
    /// back to the pane that had it, except on the word of an open `Earlier`, where it folds the group first. The row of a tab hears them, and so does the word of the group
    /// `Earlier` when the keyboard stands on it (`earlier_head`).
    pub(super) fn rail_key(&mut self, event: &KeyDownEvent, window: &mut Window, cx: &mut Context<Self>) {
        let m = &event.keystroke.modifiers;
        // A typed letter picks the tab whose name begins with it (`files_view::jump_to_letter`, the rule of the Files tree and the Changes list); a capital and a letter with AltGr are letters of it, and the
        // keys of the walk are plain ones.
        let letter = files_view::typed_letter(&event.keystroke);
        if m.platform || m.function || ((m.control || m.alt || m.shift) && letter.is_none()) {
            return;
        }
        let Some(own) = self.listed_tabs(window, cx) else { return };
        // With another computer open the keys walk every computer's rows as the list draws them (`listed_stops`, b900); with one, this window's tabs.
        let order: Vec<model::Stop> = self.listed_stops(window, cx).unwrap_or_else(|| own.iter().map(|place| model::Stop::Own(*place)).collect());
        let key = event.keystroke.key.as_str();
        // The rows of the list's last group follow the last tab: the tabs and they are one list for the keys.
        let earlier = self.earlier_rows_now(cx);
        let here_tab = self.areas.pick.and_then(|id| self.tabs.iter().position(|tab| tab.id == id)).unwrap_or(self.active);
        let here = match self.areas.far_pick {
            Some((computer, tab)) => model::Stop::Far { computer, tab },
            None => model::Stop::Own(here_tab),
        };
        match key {
            "up" | "down" | "home" | "end" | "pageup" | "pagedown" => {
                cx.stop_propagation();
                // Down from the word of the open group goes into its rows: they are a list with keys of their own, not rows of this walk.
                if key == "down" && self.files.sessions.open && self.areas.earlier.is_some_and(|place| place < earlier.len()) {
                    self.enter_earlier_body(window, cx);
                    return;
                }
                let at = match self.areas.earlier.filter(|place| *place < earlier.len()) {
                    Some(place) => order.len() + place,
                    None => order.iter().position(|stop| *stop == here).unwrap_or(0),
                };
                let count = order.len() + earlier.len();
                if let Some(next) = controls::walk(key, at, count, event.is_held).or_else(|| controls::walk_page(key, at, count, controls::PAGE)) {
                    self.rail_pick_at(&order, next, cx);
                }
            }
            "enter" | "space" => {
                cx.stop_propagation();
                if let Some(row) = self.areas.earlier.and_then(|place| earlier.get(place).copied()) {
                    self.earlier_enter(row, window, cx);
                    return;
                }
                // A row of another computer: pressed as the pointer presses it, which brings that computer to the front and gives its pane the keyboard.
                if let Some((computer, tab)) = self.areas.far_pick {
                    self.areas.let_go();
                    self.far_row_pressed(computer, tab, cx);
                    self.put_the_drawer_away(cx);
                    cx.notify();
                    return;
                }
                self.areas.pick = None;
                self.select_tab_at(here_tab, window, cx);
                // The tab that is in front already is not selected again; the keyboard goes to its pane all the same.
                self.focus_current(window, cx);
                // A tab chosen with a key is the drawer's work done (a hidden list).
                self.put_the_drawer_away(cx);
                cx.notify();
            }
            "escape" => {
                cx.stop_propagation();
                // The word of the OPEN group has the pick (the Escape of its filter put it there, `session_filter_to_list`): this Escape folds the group and the keyboard stays
                // on the word, and the next one gives it back to the pane (`design61_sessions_one_column`, s3).
                if self.files.sessions.open && self.areas.earlier.is_some_and(|place| place < earlier.len()) {
                    self.toggle_earlier(window, cx);
                    cx.notify();
                    return;
                }
                self.areas.let_go();
                self.focus_current(window, cx);
                cx.notify();
            }
            _ => {
                // A typed letter picks the next tab whose name begins with it, coming round; a tab of another computer has no name here and is passed over. A pick opens nothing, as an arrow's does not.
                let Some(letter) = letter else { return };
                let at = match self.areas.earlier.filter(|place| *place < earlier.len()) {
                    Some(_) => order.len().saturating_sub(1),
                    None => order.iter().position(|stop| *stop == here).unwrap_or(0),
                };
                let name_of = |row: usize| match order.get(row) {
                    Some(model::Stop::Own(place)) => Some(self.tab_label(*place, cx).0),
                    _ => None,
                };
                if let Some(next) = files_view::jump_to_letter(letter, at, order.len(), name_of) {
                    cx.stop_propagation();
                    self.rail_pick_at(&order, next, cx);
                }
            }
        }
    }

    /// The stop `next` of the walk (the stops of `order`, then the rows of the group `Earlier`) is picked: where an arrow key or a typed letter puts the pick.
    fn rail_pick_at(&mut self, order: &[model::Stop], next: usize, cx: &mut Context<Self>) {
        if next >= order.len() {
            self.areas.pick_earlier(next - order.len());
            cx.notify();
            return;
        }
        match order[next] {
            model::Stop::Own(place) => {
                if let Some(tab) = self.tabs.get(place) {
                    self.areas.earlier = None;
                    self.areas.far_pick = None;
                    self.areas.pick = Some(tab.id);
                    cx.notify();
                }
            }
            model::Stop::Far { computer, tab } => {
                self.areas.earlier = None;
                self.areas.pick = None;
                self.areas.far_pick = Some((computer, tab));
                cx.notify();
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    use Area::*;

    #[test]
    fn the_areas_go_round_in_the_order_of_the_window_and_back() {
        let all = [Rail, Sessions, Panes, Files];
        assert_eq!(step(&all, Some(Panes), 1), Some(Files));
        assert_eq!(step(&all, Some(Files), 1), Some(Rail), "round the end");
        assert_eq!(step(&all, Some(Rail), -1), Some(Files), "and round the start");
        assert_eq!(step(&all, Some(Sessions), -1), Some(Rail));
    }

    #[test]
    fn an_area_that_is_not_drawn_is_passed_over() {
        let shown = [Panes, Files];
        assert_eq!(step(&shown, Some(Panes), -1), Some(Files), "the panel at the left and the list are not there: back from the panes is the files");
        assert_eq!(step(&shown, Some(Files), 1), Some(Panes));
        assert_eq!(step(&[Rail, Panes], Some(Panes), 1), Some(Rail));
    }

    #[test]
    fn a_keyboard_that_is_in_none_of_them_starts_from_the_panes() {
        assert_eq!(step(&[Rail, Panes, Files], None, 1), Some(Files));
        assert_eq!(step(&[Rail, Panes, Files], None, -1), Some(Rail));
        assert_eq!(step(&[Rail, Panes, Files], Some(Sessions), 1), Some(Files), "an area that is not drawn is none either");
    }

    #[test]
    fn with_only_the_panes_there_is_one_place_to_go_and_with_none_nowhere() {
        assert_eq!(step(&[Panes], Some(Panes), 1), Some(Panes));
        assert_eq!(step(&[], Some(Panes), 1), None);
    }

    #[test]
    fn the_ring_is_clear_for_two_thirds_of_its_time_and_then_fades_out() {
        assert_eq!(clearness(0.0), 1.0);
        assert_eq!(clearness(0.5), 1.0);
        assert!(clearness(0.8) < 1.0 && clearness(0.8) > 0.0);
        assert_eq!(clearness(1.0), 0.0);
    }

    #[test]
    fn every_area_has_a_name_for_its_ring() {
        let names: Vec<&str> = [Rail, Sessions, Panes, Files].iter().map(|area| area.slug()).collect();
        assert_eq!(names, ["rail", "sessions", "panes", "files"]);
    }
}
