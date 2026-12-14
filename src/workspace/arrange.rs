//! The window's side of arranging panes from outside: a command line (`cursio pane split|focus|zoom|move|swap|resize|equalize|park|float`, `cursio tab rename|move|pin|unpin|reopen`) or a tool of `cursio mcp` over them. The tabs, the splits, which pane is zoomed and what a tab is called are
//! this window's (the server knows panes and not tabs), so the server offers the work to the windows that said they carry it out (`wire::Arrange`, `Session::News::Arrange`, `server_arrange.rs`) and each answers with what it did.
//!
//! One rule runs through all of it: arranging panes behind a person's back leaves the person where they are. What a person looks at is the tab in front and the pane that has the keyboard in it (`ArrangeView`); a split puts its new pane in
//! without the keyboard, a move or a swap brings the view back to the pane that had it (it follows that pane where that is the one that moved), and a zoom that would hide the pane with the keyboard, or a `focus` that would take it away, goes
//! only where the person allowed agents to move the focus (`agents_may_focus`, as `cursio tab go` does). The arithmetic of room and of a divider's move is `pane_arrange.rs`, which a test holds without a window.

use super::*;
use crate::config::{Focus, focus_for};
use crate::layout::Place;
use crate::pane_arrange::{self, axis_of, room_beside, room_for_split, says, share_of_percent, side_of};
use crate::wire::{Arrange, Edge, Goes, Outcome, REFUSED, Resizing, Toward, ZoomTo};

/// What the person looks at, kept while panes are arranged: the tab in front, the pane that has the keyboard in it, and the pane that tab has zoomed.
pub(super) struct ArrangeView {
    tab: u64,
    pane: PaneId,
    zoomed: Option<PaneId>,
}

/// A rule held the work back (a person's setting): the command line ends 5 for it.
fn refused(why: impl AsRef<str>) -> Outcome {
    Outcome::Refused { why: format!("{REFUSED}{}", why.as_ref()) }
}

/// The layout does not allow it (no room, nothing there): a fact, told as it is.
fn cannot(why: impl Into<String>) -> Outcome {
    Outcome::Refused { why: why.into() }
}

fn done(said: impl Into<String>) -> Outcome {
    Outcome::Done { said: Some(said.into()) }
}

/// The least that a pane keeps along a split, as whole points for the words of a refusal.
fn least() -> u32 {
    layout::MIN_PANE as u32
}

impl Workspace {
    /// The server offers this window a piece of work to arrange panes (`News::Arrange`). `new` is the pane that a split has made, to be put where the split says; it asks for no answer (`ticket` 0). Every other piece is answered to the server with what came of it.
    pub(super) fn arrange_asked(&mut self, ticket: u64, what: Arrange, new: Option<&PaneInfo>, window: &mut Window, cx: &mut Context<Self>) {
        let outcome = self.arrange_outcome(&what, new, window, cx);
        if ticket != 0 {
            self.session.request(&Request::ArrangeDone { ticket, outcome });
        }
    }

    /// What this window does with `what`, and what it says of it.
    pub(super) fn arrange_outcome(&mut self, what: &Arrange, new: Option<&PaneInfo>, window: &mut Window, cx: &mut Context<Self>) -> Outcome {
        match (what, new) {
            (Arrange::Split { .. }, Some(info)) => {
                self.arrange_split_placed(what, info, window, cx);
                Outcome::Done { said: None }
            }
            (Arrange::Split { pane, edge, share, .. }, None) => self.arrange_split_room(*pane, *edge, *share, window),
            (Arrange::Focus { pane }, _) => self.arrange_focus(*pane, window, cx),
            (Arrange::Zoom { pane, to }, _) => self.arrange_zoom(*pane, *to, window, cx),
            (Arrange::Move { pane, goes }, _) => self.arrange_move(*pane, *goes, window, cx),
            (Arrange::Swap { pane, with }, _) => self.arrange_swap(*pane, *with, window, cx),
            (Arrange::Resize { pane, size }, _) => self.arrange_resize(*pane, *size, window, cx),
            (Arrange::RenameTab { pane, name }, _) => self.arrange_rename(*pane, name.as_deref(), cx),
            (Arrange::Equalize { pane }, _) => self.arrange_equalize(*pane, cx),
            (Arrange::Park { pane }, _) => self.arrange_park(*pane, window, cx),
            (Arrange::Float { pane, on }, _) => self.arrange_float(*pane, *on, window, cx),
            (Arrange::MoveTab { pane, edge }, _) => self.arrange_move_tab(*pane, *edge, window, cx),
            (Arrange::PinTab { pane, on }, _) => self.arrange_pin(*pane, *on, cx),
            (Arrange::ReopenTab, _) => self.arrange_reopen(window, cx),
            (Arrange::FocusToward { pane, toward }, _) => self.arrange_toward(*pane, *toward, window, cx),
        }
    }

    /// What the person looks at now (none for a window with no tab).
    pub(super) fn arrange_view(&self) -> Option<ArrangeView> {
        let tab = self.tabs.get(self.active)?;
        Some(ArrangeView { tab: tab.id, pane: tab.focused, zoomed: tab.zoomed })
    }

    /// Puts the view back after panes were moved: the tab that has the pane that had the keyboard is in front with the keyboard in that pane, and the tab that was in front keeps the zoom it had. The pane that had the keyboard is followed
    /// where it was moved, and not left behind in a tab that nobody looks at; a pane that is gone leaves the window as the move left it.
    pub(super) fn arrange_view_back(&mut self, view: Option<ArrangeView>, window: &mut Window, cx: &mut Context<Self>) {
        let Some(view) = view else { return };
        let Some(ix) = self.tab_of_pane(view.pane) else { return };
        let tab = &mut self.tabs[ix];
        if tab.id == view.tab {
            tab.zoomed = layout::keep_zoom(view.zoomed, &tab.root);
        }
        tab.focused = view.pane;
        self.active = ix;
        self.focus_current(window, cx);
        self.touch(cx);
        cx.notify();
    }

    /// Whether the pane is a float of its tab, which is in no tree and so has no place to split, move or resize.
    fn arrange_is_float(&self, ix: usize, pane: PaneId) -> bool {
        self.tabs.get(ix).is_some_and(|tab| self.float.get(tab.id, pane).is_some())
    }

    /// The first step of a split: whether the pane has the room for two. A pane that is zoomed is judged where the split will find it, in its place among the others (a split does not end the zoom, so the new pane waits behind it).
    fn arrange_split_room(&self, pane: PaneId, edge: Edge, share: Option<u32>, window: &Window) -> Outcome {
        let Some(ix) = self.tab_of_pane(pane) else { return Outcome::Absent };
        if self.arrange_is_float(ix, pane) {
            return cannot(says::float_has_no_place_to_split(pane));
        }
        let percent = share.unwrap_or(50).clamp(5, 95);
        let (area, gap) = (self.panes_area(window), pane_gap());
        let tab = &self.tabs[ix];
        let Some(rect) = tab.root.layout(area, gap).rect_of(pane) else { return Outcome::Absent };
        if !room_for_split(rect, axis_of(edge), gap, share_of_percent(percent)) {
            return cannot(says::no_room_to_split(pane, edge, percent, least()));
        }
        match layout::keep_zoom(tab.zoomed, &tab.root) {
            Some(zoomed) => Outcome::Done { said: Some(says::split_behind_a_zoom(zoomed)) },
            None => Outcome::Done { said: None },
        }
    }

    /// The second step of a split: the server started the pane `info` and it stands against the edge of the pane it was split from, taking the share said. It does not take the keyboard, and the zoom of the tab is left as it was. Where the pane it was
    /// to stand beside is gone, or is no longer in a tree, it stands as any pane does that was started from outside.
    fn arrange_split_placed(&mut self, what: &Arrange, info: &PaneInfo, window: &mut Window, cx: &mut Context<Self>) {
        let Arrange::Split { pane, edge, share, .. } = what else { return };
        if self.panes.contains_key(&info.id) {
            return;
        }
        let beside = self.tab_of_pane(*pane).filter(|ix| !self.arrange_is_float(*ix, *pane));
        let Some(ix) = beside else {
            self.adopt(info, window, cx);
            return;
        };
        // A command that ended at once (`--run true`) has left a pane that is closed, as any pane that ended is, and no place is made for it.
        if info.exited == Some(0) {
            self.session.request(&Request::Close { pane: info.id });
            return;
        }
        let new = self.attach_pane(info, window, cx);
        let share = share_of_percent(share.unwrap_or(50).clamp(5, 95));
        let tab = &mut self.tabs[ix];
        tab.root = tab.root.clone().insert_leaf(*pane, new, side_of(*edge), share);
        self.touch(cx);
        cx.notify();
    }

    /// `pane focus`: the keyboard goes to the pane, and its tab to the front, when the person allowed agents to do that. Else the pane is the one that its tab has the keyboard in when the person comes to it, and the person is told with a note that
    /// has a Go button, as for any tab that something else asks them to look at (`arrived`).
    fn arrange_focus(&mut self, pane: PaneId, window: &mut Window, cx: &mut Context<Self>) -> Outcome {
        let Some(ix) = self.tab_of_pane(pane) else { return Outcome::Absent };
        if focus_for(self.config.agents_may_focus, true) == Focus::Go {
            if ix != self.active {
                self.select_tab_at(ix, window, cx);
            }
            self.focus_pane(pane, window, cx);
            return done(says::has_the_keyboard(pane));
        }
        if ix == self.active {
            return done(says::in_front_and_the_keyboard_stays(pane));
        }
        let tab = &mut self.tabs[ix];
        if !self.float.is_minimized(tab.id, pane) {
            tab.focused = pane;
            // A pane that is asked for is shown: the zoom on another one is let go of (a float is over the zoomed pane already).
            if tab.root.contains(pane) && tab.zoomed.is_some_and(|zoomed| zoomed != pane) {
                tab.zoomed = None;
            }
        }
        self.arrived(ix, true, window, cx);
        self.touch(cx);
        done(says::the_person_was_asked(pane))
    }

    /// `pane zoom`: the pane is made as large as its tab, or put back. A zoom that would hide the pane that has the keyboard in the tab in front is a move of the person's focus, and goes only where agents may do that; in a tab behind, and for the pane
    /// that has the keyboard, it is the tab's own business.
    fn arrange_zoom(&mut self, pane: PaneId, to: ZoomTo, window: &mut Window, cx: &mut Context<Self>) -> Outcome {
        let Some(ix) = self.tab_of_pane(pane) else { return Outcome::Absent };
        if self.arrange_is_float(ix, pane) {
            return cannot(says::float_has_no_zoom(pane));
        }
        let tab = &self.tabs[ix];
        let zoomed = layout::keep_zoom(tab.zoomed, &tab.root);
        let on = match to {
            ZoomTo::On => true,
            ZoomTo::Off => false,
            ZoomTo::Toggle => zoomed != Some(pane),
        };
        if !on {
            return match zoomed {
                Some(now) if now == pane => {
                    self.tabs[ix].zoomed = None;
                    self.touch(cx);
                    cx.notify();
                    done(says::back_among_the_panes(pane))
                }
                other => done(says::not_zoomed(pane, other)),
            };
        }
        if zoomed == Some(pane) {
            return done(says::zoomed_already(pane));
        }
        if !tab.root.zoomable(pane) {
            return cannot(says::the_only_pane(pane));
        }
        let hides_the_keyboard = ix == self.active && tab.focused != pane;
        if hides_the_keyboard && focus_for(self.config.agents_may_focus, true) != Focus::Go {
            return refused(says::zoom_would_hide_the_keyboard(pane));
        }
        let tab = &mut self.tabs[ix];
        tab.zoomed = Some(pane);
        tab.focused = pane;
        if ix == self.active {
            self.focus_current(window, cx);
        }
        self.touch(cx);
        cx.notify();
        done(says::is_zoomed(pane))
    }

    /// `pane move`: the pane goes against an edge of another pane (in the same tab or another), or out to a tab of its own. Judged before anything moves, so that a move that cannot be done changes nothing: the room that the pane that it goes beside has
    /// once the moved pane is out of the way, floats (which are in no tree), a pane of another window. The only pane of a tab may go beside a pane of another tab, which ends its own tab.
    fn arrange_move(&mut self, pane: PaneId, goes: Goes, window: &mut Window, cx: &mut Context<Self>) -> Outcome {
        let Some(from) = self.tab_of_pane(pane) else { return Outcome::Absent };
        if self.arrange_is_float(from, pane) {
            return cannot(says::float_cannot_be_moved(pane));
        }
        match goes {
            Goes::Alone => {
                if self.float.panes(&self.tabs[from]).len() == 1 {
                    return done(says::alone_in_its_tab_already(pane));
                }
                let view = self.arrange_view();
                self.move_pane_to(pane, None, Place::Alone, false, window, cx);
                self.arrange_view_back(view, window, cx);
                done(says::in_a_tab_of_its_own(pane))
            }
            Goes::Beside { pane: other, edge } => {
                if other == pane {
                    return cannot(says::CANNOT_GO_BESIDE_ITSELF);
                }
                let Some(to) = self.tab_of_pane(other) else {
                    return cannot(says::other_is_in_no_tab_to_go_beside(other, pane));
                };
                if self.arrange_is_float(to, other) {
                    return cannot(says::other_floats(other));
                }
                let (area, gap) = (self.panes_area(window), pane_gap());
                // Within one tab the room is what is left when the moved pane is out of it.
                let tree = if from == to { self.tabs[to].root.clone().remove(pane) } else { Some(self.tabs[to].root.clone()) };
                if !tree.is_some_and(|tree| room_beside(&tree, area, gap, other, edge)) {
                    return cannot(says::no_room_beside(other, pane, least()));
                }
                let ends_its_tab = from != to && self.float.panes(&self.tabs[from]).len() == 1;
                let view = self.arrange_view();
                self.move_pane_to(pane, Some(to), Place::Beside(other, side_of(edge)), ends_its_tab, window, cx);
                self.arrange_view_back(view, window, cx);
                done(says::now_stands(pane, edge, other))
            }
        }
    }

    /// `pane swap`: the two panes change places, each with the room and the neighbours of the other, in one tab or between two.
    fn arrange_swap(&mut self, pane: PaneId, with: PaneId, window: &mut Window, cx: &mut Context<Self>) -> Outcome {
        let Some(a) = self.tab_of_pane(pane) else { return Outcome::Absent };
        if pane == with {
            return cannot(says::CANNOT_CHANGE_PLACES_WITH_ITSELF);
        }
        let Some(b) = self.tab_of_pane(with) else {
            return cannot(says::other_is_in_no_tab_to_swap_with(with, pane));
        };
        for (ix, id) in [(a, pane), (b, with)] {
            if self.arrange_is_float(ix, id) {
                return cannot(says::float_cannot_change_places(id));
            }
        }
        let view = self.arrange_view();
        self.move_pane_to(pane, Some(b), Place::Swap(with), false, window, cx);
        self.arrange_view_back(view, window, cx);
        done(says::changed_places(pane, with))
    }

    /// `pane resize`: the divider that the pane's edge lies against moves by steps, or to the share of the tab that the pane is asked to have; the split gives what it can, and the answer says what the pane has afterwards.
    fn arrange_resize(&mut self, pane: PaneId, size: Resizing, window: &mut Window, cx: &mut Context<Self>) -> Outcome {
        let Some(ix) = self.tab_of_pane(pane) else { return Outcome::Absent };
        if self.arrange_is_float(ix, pane) {
            return cannot(says::float_has_no_divider(pane));
        }
        let (area, gap) = (self.panes_area(window), pane_gap());
        let root = &self.tabs[ix].root;
        let resized = match size {
            Resizing::Step { toward, steps } => pane_arrange::stepped(root, area, gap, pane, side_of(toward), steps.max(1)),
            Resizing::Share { wide, percent } => pane_arrange::shared(root, area, gap, pane, wide, percent),
        };
        let moved = match resized {
            Ok(moved) => moved,
            Err(why) => return cannot(why),
        };
        if moved.changed {
            self.tabs[ix].root.set_ratio(&moved.path, moved.ratio);
            self.touch(cx);
            cx.notify();
        }
        let way = says::way_of(moved.wide);
        let now = pane_arrange::share_of(&self.tabs[ix].root, area, gap, pane, moved.wide);
        let Some(now) = now else {
            return done(says::was_resized(pane));
        };
        let said = match size {
            Resizing::Step { .. } if !moved.changed => says::cannot_go_further(pane, now, way, least()),
            Resizing::Share { percent, .. } if now.abs_diff(percent) > 1 => {
                says::not_that_share(pane, now, way, percent, least())
            }
            _ => says::share_is(pane, now, way),
        };
        done(said)
    }

    /// `tab rename`: the tab that holds the pane is given the name, or its own name back where none is said. A tab that the person is renaming this moment is theirs.
    fn arrange_rename(&mut self, pane: PaneId, name: Option<&str>, cx: &mut Context<Self>) -> Outcome {
        let Some(ix) = self.tab_of_pane(pane) else { return Outcome::Absent };
        let id = self.tabs[ix].id;
        if self.renaming.as_ref().is_some_and(|renaming| renaming.tab == id) {
            return refused(says::THE_PERSON_IS_RENAMING);
        }
        let new = match name {
            Some(typed) => match tabs::clean_name(typed) {
                Some(clean) => Some(clean),
                None => return cannot(says::NO_NAME_FOR_A_TAB),
            },
            None => None,
        };
        self.tabs[ix].name = new.clone();
        self.touch(cx);
        cx.notify();
        done(match new {
            Some(name) => says::tab_is_called(pane, &name),
            None => says::tab_has_its_own_name(pane),
        })
    }

    /// `pane equalize`: every split of the tab that holds the pane is given an even share, as `Equalize panes` does for the tab in front. Floats are in no split, so they stay as they are.
    fn arrange_equalize(&mut self, pane: PaneId, cx: &mut Context<Self>) -> Outcome {
        let Some(ix) = self.tab_of_pane(pane) else { return Outcome::Absent };
        if self.tabs[ix].root.leaves().len() < 2 {
            return done(says::nothing_to_equalize(pane));
        }
        self.tabs[ix].root.balance();
        self.touch(cx);
        cx.notify();
        done(says::panes_equalized(pane))
    }

    /// `pane park`: the pane leaves its tab and goes among the parked panes, still running (what `Park pane` does). The view is put back as for a move: a pane that was parked while it had the keyboard leaves the keyboard where
    /// the park put it.
    fn arrange_park(&mut self, pane: PaneId, window: &mut Window, cx: &mut Context<Self>) -> Outcome {
        if self.is_parked(pane) {
            return done(says::parked_already(pane));
        }
        if self.tab_of_pane(pane).is_none() {
            return Outcome::Absent;
        }
        if self.is_browser_pane(pane) {
            return cannot(says::the_browser_stays_in_its_tab(pane));
        }
        let view = self.arrange_view();
        if !self.park_pane(pane, window, cx) {
            return cannot(says::could_not_park(pane));
        }
        self.arrange_view_back(view, window, cx);
        done(says::is_parked(pane))
    }

    /// `pane float`: the pane pops out of its tab's split into a corner (`on`), goes back into the split (`on` false), or does the one that it does not now. A tab keeps one pane in its split and three floats at most, and the
    /// Browser stays in its tab (`float_hand` says it as the window's own line does); the words are the command line's, not the window's.
    fn arrange_float(&mut self, pane: PaneId, on: Option<bool>, window: &mut Window, cx: &mut Context<Self>) -> Outcome {
        if self.tab_of_pane(pane).is_none() {
            return Outcome::Absent;
        }
        let hand = self.float_hand(pane);
        let floats = hand == float::Hand::Return;
        let want = on.unwrap_or(!floats);
        if want == floats {
            return done(if floats { says::floats_already(pane) } else { says::is_tiled_already(pane) });
        }
        if let float::Hand::Cannot(why) = hand {
            return cannot(match why {
                float::Refusal::Browser => says::the_browser_stays_in_its_tab(pane),
                float::Refusal::Narrow => says::too_narrow_to_float(pane),
                float::Refusal::Split | float::Refusal::Cap | float::Refusal::Pile => says::cannot_float(pane),
            });
        }
        let view = self.arrange_view();
        let moved = if want { self.pop_out(pane, window, cx) } else { self.return_to_split(pane, window, cx) };
        if !moved {
            return cannot(says::could_not_float(pane, want));
        }
        self.arrange_view_back(view, window, cx);
        done(if want { says::is_floating(pane) } else { says::is_docked(pane) })
    }

    /// `tab move`: the tab that holds the pane goes a place toward the start of the list of tabs (`Left`, `Up`) or toward its end, as the keys of `Move tab left` do for the tab in front: along the list where the tabs are in the
    /// list, along the strip else, where a pinned tab stays among the pinned. At the end of its row it stays, and says so.
    fn arrange_move_tab(&mut self, pane: PaneId, edge: Edge, window: &mut Window, cx: &mut Context<Self>) -> Outcome {
        let Some(ix) = self.tab_of_pane(pane) else { return Outcome::Absent };
        let back = matches!(edge, Edge::Left | Edge::Up);
        let by_list = self.listed_tabs(window, cx).is_some();
        let (can_back, can_forward) = self.tab_can_move(ix, by_list, cx);
        if !(if back { can_back } else { can_forward }) {
            return done(says::tab_stays(pane, back));
        }
        self.move_tab_by(ix, if back { -1 } else { 1 }, window, cx);
        done(says::tab_moved(pane, back))
    }

    /// `tab pin` and `tab unpin`: the tab that holds the pane is pinned to the start of the row, or has its pin taken off. Where the person asked to be asked before a pin is taken off, it is a rule that holds the work back, and the
    /// pin stays: the window does not put a question to the person for a command that was typed.
    fn arrange_pin(&mut self, pane: PaneId, on: bool, cx: &mut Context<Self>) -> Outcome {
        let Some(ix) = self.tab_of_pane(pane) else { return Outcome::Absent };
        let (id, pinned) = (self.tabs[ix].id, self.tabs[ix].pinned);
        if pinned == on {
            return done(says::pin_is_so_already(pane, on));
        }
        if !on && self.config.ask_before_unpin {
            return refused(says::UNPIN_IS_ASKED_FIRST);
        }
        self.set_pinned(id, on, cx);
        done(says::pin_is_now(pane, on))
    }

    /// `tab reopen`: the tab that was closed last comes back, as `Reopen Closed Tab` brings it, behind the tab in front (the view is put back, as for a tab that is opened from outside). A window that closed no tab has nothing to say, and
    /// the next window is asked.
    fn arrange_reopen(&mut self, window: &mut Window, cx: &mut Context<Self>) -> Outcome {
        if self.closed.is_empty() {
            return Outcome::Absent;
        }
        let (view, tabs_before) = (self.arrange_view(), self.tabs.len());
        self.reopen_closed_tab(0, window, cx);
        // A tab whose folder is gone is not made: the window says why in a note of its own, and no tab came back.
        if self.tabs.len() <= tabs_before {
            return cannot(says::THE_CLOSED_TAB_COULD_NOT_COME_BACK);
        }
        self.arrange_view_back(view, window, cx);
        done(says::THE_CLOSED_TAB_COMES_BACK)
    }

    /// `pane focus` with a way: the keyboard goes to the pane after or before `pane` in the order that the keys step through its tab (the tiles, then the floats over them, none that is put away or hidden by a zoom), or to the
    /// pane that lies against one side of it, and the tab comes to the front. It is a person's command (the server refuses it for an agent), so it moves the view as `Next pane` does.
    fn arrange_toward(&mut self, pane: PaneId, toward: Toward, window: &mut Window, cx: &mut Context<Self>) -> Outcome {
        let Some(ix) = self.tab_of_pane(pane) else { return Outcome::Absent };
        let tab = &self.tabs[ix];
        let next = match toward {
            Toward::Next | Toward::Previous => {
                let mut order = self.float.panes(tab);
                if let Some(zoomed) = tab.zoomed {
                    order.retain(|other| *other == zoomed || self.float.get(tab.id, *other).is_some());
                }
                order.retain(|other| !self.float.is_minimized(tab.id, *other));
                let Some(at) = order.iter().position(|other| *other == pane) else {
                    return cannot(says::not_among_the_panes_to_step_to(pane));
                };
                let step: isize = if toward == Toward::Next { 1 } else { -1 };
                order[(at as isize + step).rem_euclid(order.len() as isize) as usize]
            }
            Toward::Side(edge) => match self.float.get(tab.id, pane) {
                // A float is in no tree and has no neighbours: a way that points away from it goes to the pane it floats over.
                Some(float) => self.float.owner(tab, float),
                // A tab that is zoomed shows one pane and has no neighbours, as its keys find none.
                None => match layout::neighbour(&tab.root.layout_zoomed(self.panes_area(window), pane_gap(), tab.zoomed), pane, side_of(edge)) {
                    Some(next) => next,
                    None => return cannot(says::no_pane_lies_there(pane, edge)),
                },
            },
        };
        if next == pane {
            return cannot(says::no_other_pane_to_go_to(pane));
        }
        if ix != self.active {
            self.select_tab_at(ix, window, cx);
        }
        self.focus_pane(next, window, cx);
        done(says::has_the_keyboard(next))
    }
}
