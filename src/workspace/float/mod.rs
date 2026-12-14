//! Floating panes (`build81`, Tern 0.9.5's picture in picture): a pane that leaves its tab's split and stands over the others in a corner,
//! in its own frame, and still runs, takes keys and has its place in the tab.
//!
//! A float is in no tree: `Node::remove` took its leaf out as the park does, so the tiled panes share the whole room, but the pane stays in
//! `Workspace::panes` with its program, name and colour, and in the tab by what this module keeps. The floats of a tab are kept here, by the
//! tab's id, and not as a field of `Tab`: about twenty `Tab { .. }` literals (most in the tests of other changes) would each need the new field.
//! Every place that asked a tab "which panes are yours" through `tab.root.leaves()` or `tab.root.contains(id)` now asks `Floats::panes` or
//! `Floats::holds` when it means EVERY pane (the agents in the tab, the programs to end with it, where a pane is, what names the tab) and keeps
//! the tree only where it means the tiled ones (geometry: the layout, the dividers, a split, the zoom, a drop beside a pane). The table of
//! which is which, file by file, is in the report of `build81_pip_and_pane_menu`.
//!
//! `model.rs` is the arithmetic (corners, sizes, where a float goes back to) and pinned in its own tests; this file is what the window holds.

mod cast;
mod fresh;
pub(super) mod frame;
mod minimize;
pub(super) mod model;
pub(super) mod morph;
mod put_away;
mod state;
pub(super) mod strip;

use super::*;
use crate::layout::{Place, Side};
pub(super) use model::{Corner, Float, Home, MAX_FLOATS};
pub(super) use state::{from_state, to_state};

/// What the window holds of floats: the floats of each tab, in the order they popped out.
#[derive(Clone, Debug, Default, PartialEq)]
pub(super) struct Floats {
    by_tab: HashMap<u64, Vec<Float>>,
    /// A resize that is on: the grip that was pressed and where (`frame.rs`).
    grab: Option<frame::Grab>,
    /// When a key was last typed in the pane under a float, on the motion clock, and when the window is next drawn again for the end of the
    /// see-through. Cells, because the frame that draws a float only reads the window.
    typed: std::cell::Cell<Option<Instant>>,
    repaint: std::cell::Cell<Option<Instant>>,
    /// The panes that the server has been told float (`Request::Float`), so that it is told what changed and nothing twice.
    told: std::collections::BTreeSet<PaneId>,
    /// The floats of each tab that `Minimize all floating panes` put away, so that its next press brings back those and no other: a float that a person
    /// put away with its own minus stays away (Rex's `FloatingVisibilityMemory`, b2272). A float that comes back some other way, or is gone, leaves it
    /// at once (`came_back`, `take`).
    away_by_all: HashMap<u64, Vec<PaneId>>,
    /// Whether a window test asks to see the card of a pane on its way (`morph.rs`). A test sees a move as it ends, as a scripted run does, because a card stands for the frame or the chip
    /// of its pane while it moves and most tests read those; the tests of the card turn this on. Not read outside tests.
    pub(in crate::workspace) morphs_asked: bool,
}

impl Floats {
    /// The floats of a tab, first popped out first. None for a tab that has none.
    pub(super) fn of(&self, tab: u64) -> &[Float] {
        self.by_tab.get(&tab).map(Vec::as_slice).unwrap_or(&[])
    }

    /// The float that is the pane `pane` of the tab `tab`.
    pub(super) fn get(&self, tab: u64, pane: PaneId) -> Option<&Float> {
        self.of(tab).iter().find(|float| float.pane == pane)
    }

    pub(super) fn get_mut(&mut self, tab: u64, pane: PaneId) -> Option<&mut Float> {
        self.by_tab.get_mut(&tab)?.iter_mut().find(|float| float.pane == pane)
    }

    /// The floats of a tab that are drawn: all but the minimized ones, first popped out first. A minimized float is still one of the tab's floats
    /// (`of`, `panes`, `holds` count it: its program runs and the rail lists it); this is what is on the screen.
    pub(super) fn drawn(&self, tab: u64) -> impl Iterator<Item = &Float> {
        self.of(tab).iter().filter(|float| !float.minimized)
    }

    /// The floats of a tab that are minimized, first popped out first: one chip each in the strip.
    pub(super) fn minimized(&self, tab: u64) -> impl Iterator<Item = &Float> {
        self.of(tab).iter().filter(|float| float.minimized)
    }

    /// Whether `pane` is a float of `tab` that is minimized.
    pub(super) fn is_minimized(&self, tab: u64, pane: PaneId) -> bool {
        self.get(tab, pane).is_some_and(|float| float.minimized)
    }

    /// The floats of `tab` that `Minimize all floating panes` put away and that are away still, first popped out first.
    pub(super) fn put_away_by_all(&self, tab: u64) -> Vec<PaneId> {
        let Some(kept) = self.away_by_all.get(&tab) else { return Vec::new() };
        self.minimized(tab).map(|float| float.pane).filter(|pane| kept.contains(pane)).collect()
    }

    /// Whether the next press of `Minimize all floating panes` brings floats back: none of the tab's floats is drawn, and the last press put some of
    /// them away.
    pub(super) fn all_can_come_back(&self, tab: u64) -> bool {
        self.drawn(tab).next().is_none() && !self.put_away_by_all(tab).is_empty()
    }

    /// `Minimize all floating panes` put these floats of `tab` away.
    pub(super) fn remember_put_away(&mut self, tab: u64, panes: &[PaneId]) {
        let kept = self.away_by_all.entry(tab).or_default();
        kept.retain(|pane| !panes.contains(pane));
        kept.extend_from_slice(panes);
    }

    /// The float `pane` of `tab` is drawn again or is no float: what remembers that it was put away by the all-press lets it go.
    pub(super) fn came_back(&mut self, tab: u64, pane: PaneId) {
        if let Some(kept) = self.away_by_all.get_mut(&tab) {
            kept.retain(|other| *other != pane);
            if kept.is_empty() {
                self.away_by_all.remove(&tab);
            }
        }
    }

    /// The panes that the server has been told float.
    #[cfg(test)]
    pub(super) fn told(&self) -> &std::collections::BTreeSet<PaneId> {
        &self.told
    }

    /// Whether no tab has a float.
    #[cfg(test)]
    pub(super) fn is_empty(&self) -> bool {
        self.by_tab.values().all(Vec::is_empty)
    }

    /// Every float of the window, with the id of its tab.
    pub(super) fn all(&self) -> impl Iterator<Item = (u64, &Float)> {
        self.by_tab.iter().flat_map(|(tab, floats)| floats.iter().map(move |float| (*tab, float)))
    }

    /// A pane popped out: it is the newest float of its tab.
    pub(super) fn add(&mut self, tab: u64, float: Float) {
        let floats = self.by_tab.entry(tab).or_default();
        floats.retain(|other| other.pane != float.pane);
        floats.push(float);
    }

    /// A float stops being one (it was returned, closed, parked or moved): what was known of it.
    pub(super) fn take(&mut self, tab: u64, pane: PaneId) -> Option<Float> {
        let floats = self.by_tab.get_mut(&tab)?;
        let at = floats.iter().position(|float| float.pane == pane)?;
        let float = floats.remove(at);
        if floats.is_empty() {
            self.by_tab.remove(&tab);
        }
        self.came_back(tab, pane);
        Some(float)
    }

    /// The tab ended: all its floats, which the caller ends with it.
    pub(super) fn forget_tab(&mut self, tab: u64) -> Vec<Float> {
        self.away_by_all.remove(&tab);
        self.by_tab.remove(&tab).unwrap_or_default()
    }

    /// A float whose pane was given another id (a pane that changed form): the same float for the new id.
    pub(super) fn replace(&mut self, tab: u64, old: PaneId, new: PaneId) {
        for pane in self.away_by_all.get_mut(&tab).into_iter().flatten().filter(|pane| **pane == old) {
            *pane = new;
        }
        for float in self.by_tab.get_mut(&tab).into_iter().flatten() {
            if float.pane == old {
                float.pane = new;
            }
            if float.owner == old {
                float.owner = new;
            }
            if let Some(home) = float.home.as_mut().filter(|home| home.beside == old) {
                home.beside = new;
            }
        }
    }

    /// EVERY pane of `tab`: the tiled ones in the order of the tree, then its floats in the order they popped out. This is what "the panes of
    /// the tab" means for what runs, what is named and what is counted; `tab.root.leaves()` is the panes that share the room.
    pub(super) fn panes(&self, tab: &Tab) -> Vec<PaneId> {
        let mut panes = tab.root.leaves();
        panes.extend(self.of(tab.id).iter().map(|float| float.pane));
        panes
    }

    /// Whether `id` is a pane of `tab`, tiled or floating.
    pub(super) fn holds(&self, tab: &Tab, id: PaneId) -> bool {
        tab.root.contains(id) || self.get(tab.id, id).is_some()
    }

    /// The tiled pane that gives `tab` its name, picture and place in the lists: the focused pane, or when a float has the keyboard the pane it
    /// floats over. Focusing a float never renames its tab (Tern 0.9.4).
    pub(super) fn lead(&self, tab: &Tab) -> PaneId {
        match self.get(tab.id, tab.focused) {
            Some(float) => self.owner(tab, float),
            None => tab.focused,
        }
    }

    /// The tiled pane that `float` is over: the one it was said to float over while that is still tiled, else the first tiled pane.
    pub(super) fn owner(&self, tab: &Tab, float: &Float) -> PaneId {
        if tab.root.contains(float.owner) { float.owner } else { tab.root.leaves().first().copied().unwrap_or(float.pane) }
    }

    /// The floats of `tab` as its miniature shows them, over a picture of `picture`: each pane with its box, in the order they popped out. A
    /// minimized float is not in the picture, as it is not on the screen.
    pub(super) fn miniatures(&self, tab: &Tab, picture: Rect) -> Vec<(PaneId, Rect)> {
        self.drawn(tab.id).map(|float| (float.pane, model::miniature(picture, float.corner, float.size))).collect()
    }

    /// The floats of `tab` as the layout of a tab that is too narrow for them has them: docked, each beside its owner on the side it would
    /// return to, in a tree that is made for the layout only (the tab's own tree is not touched, and the floats come back to their corners
    /// when the tab is wide again). A minimized float stays out of it: it is a chip, in a narrow tab as in a wide one.
    pub(super) fn docked_tree(&self, tab: &Tab, area: Rect) -> Node {
        let mut tree = tab.root.clone();
        let mut tiled = tab.root.leaves();
        for float in self.drawn(tab.id) {
            let owner = self.owner(tab, float);
            let under = tree.layout(area, pane_gap()).rect_of(owner);
            let place = model::return_place(float, &tiled, Some((owner, under)));
            if let Some(Place::Beside(target, side)) = place {
                tree = tree.insert_leaf(target, float.pane, side, 0.5);
                tiled.push(float.pane);
            }
        }
        tree
    }
}

/// What the pane `id` may do about floating, for the line of a menu, the button of a head and the palette: it can pop out, it is a float
/// and can be returned to the split, or it can do neither and the line says why.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Hand {
    PopOut,
    Return,
    Cannot(Refusal),
}

/// Why a pane cannot float, as a KIND. What the window does about a refusal (whether the menu leaves the line out, which sentence the command line says) is read from the kind and never from the
/// words, which are only drawn from it (`words`) in the language of the window and so are not the same text from one language to the next.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Refusal {
    /// The last tiled pane of a tab is the tab's split.
    Split,
    /// A tab keeps three floats at most.
    Cap,
    /// The panes of the tab have less room across than a float needs (`narrow_refusal`).
    Narrow,
    /// The pane is a card of the pile, in no tab.
    Pile,
    /// The Browser is drawn in the tiles of its tab.
    Browser,
}

impl Refusal {
    /// The words that say it, in the language of the window: what a tip, a note and a greyed line show.
    pub(super) fn words(self) -> &'static str {
        match self {
            Refusal::Split => tr!("A tab keeps one pane in its split"),
            Refusal::Cap => tr!("A tab keeps three floating panes at most"),
            Refusal::Narrow => tr!("This tab is too narrow for a floating pane: make the window wider"),
            Refusal::Pile => tr!("Deal the pane into a tab first"),
            Refusal::Browser => tr!("The Browser stays in its tab"),
        }
    }

    /// Whether nothing that a person does with the tab changes it: the last tiled pane of a tab, a Browser, a card of the pile. A tab that keeps three floats already can have one more when
    /// one of them goes, and a tab that is too narrow when the window grows.
    pub(super) fn is_never(self) -> bool {
        match self {
            Refusal::Split | Refusal::Pile | Refusal::Browser => true,
            Refusal::Cap | Refusal::Narrow => false,
        }
    }
}

impl Hand {
    /// The words of the line: one command with one name, `Float pane` for a tiled pane and `Dock pane` for a float (the pair that a toggle has everywhere else: `Zoom pane` and `Unzoom pane`).
    pub(super) fn words(self) -> &'static str {
        match self {
            Hand::Return => tr!("Dock pane"),
            Hand::PopOut | Hand::Cannot(_) => tr!("Float pane"),
        }
    }

    /// Why the line is greyed, if it is.
    pub(super) fn why_not(self) -> Option<&'static str> {
        match self {
            Hand::Cannot(why) => Some(why.words()),
            _ => None,
        }
    }

    /// Whether the pane cannot float and nothing that a person does with the tab changes it (`Refusal::is_never`). The menu leaves that line out; a tab that keeps three floats already, or is too
    /// narrow, keeps its line, greyed, and its tip says why.
    pub(super) fn is_never(self) -> bool {
        matches!(self, Hand::Cannot(why) if why.is_never())
    }
}

/// Why nothing can pop out of a tab whose panes have `room` points across, if nothing can: a tab that narrow docks its floats beside their panes (`Floats::docked_tree`), so a pane that
/// popped out would stand there as one more tile and the press would seem to have done nothing. No room at all is a window that has drawn no frame yet, which says nothing.
pub(super) fn narrow_refusal(room: f32) -> Option<Refusal> {
    (room > 0.0 && room < model::NARROW).then_some(Refusal::Narrow)
}

/// Why a pane cannot pop out of a tab that has `tiled` tiled panes and `floats` floats, if it cannot: the last tiled pane is the tab's split, and a
/// tab keeps three floats at most.
pub(super) fn refusal(tiled: usize, floats: usize) -> Option<Refusal> {
    if tiled < 2 {
        Some(Refusal::Split)
    } else if floats >= MAX_FLOATS {
        Some(Refusal::Cap)
    } else {
        None
    }
}

impl Workspace {
    /// The row of `Float pane` or `New floating pane` as the palette lists it: as it is while the pane in front can do it, and quiet with the reason as its second line where it cannot (the same
    /// words that greys the line of the pane's menu, `Hand::why_not` and `new_float_line`, and that a press says, `pop_out_at` and `new_floating_pane_over`).
    pub(super) fn float_entry(&self, command: crate::palette::Command, entry: crate::palette::Entry) -> crate::palette::Entry {
        let why = self.tabs.get(self.active).and_then(|tab| match command {
            crate::palette::Command::PopOutPane => self.float_hand(tab.focused).why_not(),
            _ => self.float_refusal(2, self.float.of(tab.id).len()).map(Refusal::words),
        });
        match why {
            Some(why) => crate::palette::Entry::off(entry, why),
            None => entry,
        }
    }

    /// Tells the server which panes float, as far as it has not been told (`Request::Float`): the word it keeps for `cursio ps` and for a
    /// window that comes up later. A word that was not sent (the link is down, or the server is of a build from before it) is sent at the next
    /// change of the arrangement, and a pane that is gone is not asked about.
    ///
    /// A pane whose shell was not asked for yet is not the server's: it would answer `no such pane`, and the pane would print that in red. The word waits until it is, and is asked for
    /// again a moment later (`again` times at most; any change of the arrangement asks as well).
    pub(super) fn tell_floats(&mut self, again: u8, cx: &mut Context<Self>) {
        let now: std::collections::BTreeSet<PaneId> = self.float.all().map(|(_, float)| float.pane).collect();
        if now == self.float.told {
            return;
        }
        let mut told = self.float.told.clone();
        let mut waiting = false;
        for &pane in now.difference(&self.float.told) {
            if self.panes.get(&pane).is_some_and(|held| !held.terminal.read(cx).has_started()) {
                waiting = true;
                continue;
            }
            if self.session.set_floating(pane, true) {
                told.insert(pane);
            }
        }
        for &pane in self.float.told.difference(&now) {
            if !self.panes.contains_key(&pane) || self.session.set_floating(pane, false) {
                told.remove(&pane);
            }
        }
        self.float.told = told;
        if waiting && again > 0 {
            cx.spawn(async move |this, cx| {
                cx.background_executor().timer(Duration::from_millis(400)).await;
                let _ = this.update(cx, |this, cx| this.tell_floats(again - 1, cx));
            })
            .detach();
        }
    }

    /// What the harness is told of the floats of each tab that has any: how many of how many, and for each where it sits, what it floats over
    /// and how big it is (the `floats:` lines of `describe`). Nothing for a window that has none, so that what a script reads is what it was.
    pub(super) fn float_report(&self) -> String {
        let mut out = String::new();
        for (ix, tab) in self.tabs.iter().enumerate() {
            let floats = self.float.of(tab.id);
            if floats.is_empty() {
                continue;
            }
            out.push_str(&format!("floats: tab {ix}: {} of {MAX_FLOATS}\n", floats.len()));
            for float in floats {
                let size = match float.size {
                    None => "default size".to_string(),
                    Some(size) => format!("size {:.0}x{:.0}%", size.w * 100.0, size.h * 100.0),
                };
                let put_away = if float.minimized { ", minimized" } else { "" };
                out.push_str(&format!("  float pane {} at {} over pane {}, {size}{put_away}\n", float.pane, float.corner.word(), self.float.owner(tab, float)));
            }
        }
        out
    }

    /// What the pane `id` may do about floating (`Hand`).
    pub(super) fn float_hand(&self, id: PaneId) -> Hand {
        let Some(tab) = self.tab_of_pane(id).and_then(|ix| self.tabs.get(ix)) else {
            return Hand::Cannot(Refusal::Pile);
        };
        // The browser is drawn in the tiles of its tab (`browser_view::pane`), one page for one keyboard; a float is a card that is over the tiles and goes away.
        if self.is_browser_pane(id) {
            return Hand::Cannot(Refusal::Browser);
        }
        if self.float.get(tab.id, id).is_some() {
            return Hand::Return;
        }
        match self.float_refusal(tab.root.leaves().len(), self.float.of(tab.id).len()) {
            Some(why) => Hand::Cannot(why),
            None => Hand::PopOut,
        }
    }

    /// Why a pane cannot pop out of a tab that has `tiled` tiled panes and `floats` floats: what `refusal` says of the split and the cap, then the room across that the panes of the window
    /// had in the last frame (`narrow_refusal`), the same for every tab.
    pub(super) fn float_refusal(&self, tiled: usize, floats: usize) -> Option<Refusal> {
        refusal(tiled, floats).or_else(|| narrow_refusal(self.surface.get().panes.w))
    }

    /// Whether the pane that is carried may be let go on a corner of another pane and pop out there: it is a pane of a tab (a card of the pile
    /// is dealt into the split, never as a float) and its tab can take one more float, or it is a float already and goes to that corner.
    pub(super) fn carried_may_float(&self) -> bool {
        self.carrying.is_some_and(|id| self.float_hand(id).why_not().is_none())
    }

    /// Whether the pane that is carried floats already: let go in a corner it is moved there, and a pane of the split is floated (`Zone::word_for`).
    pub(super) fn carried_is_float(&self) -> bool {
        self.carrying.is_some_and(|id| self.float_hand(id) == Hand::Return)
    }

    /// The size that the pane `id` has as a float when it comes out of its tile in the tab in front: the tile's own (`model::size_of_tile`). None when the box of the tile is not
    /// known (the pane is in a tab behind, or the tab was not laid out yet): the float then has the size that a float has that was never sized.
    pub(super) fn float_size_of_tile(&self, id: PaneId) -> Option<model::Size> {
        let tile = self.layout.rect_of(id)?;
        let area = super::drop_preview::area_of(&self.layout)?;
        Some(model::size_of_tile(area, tile))
    }

    /// The pane `id` pops out of its tab's split into the first free corner, and keeps the keyboard if it had it. Whether it did.
    pub(super) fn pop_out(&mut self, id: PaneId, window: &mut Window, cx: &mut Context<Self>) -> bool {
        self.pop_out_at(id, None, window, cx)
    }

    /// The same into `corner` when one is asked for (a pane let go over the corner of another): a float that stood there takes the first
    /// corner that is free, so that two floats never lie over each other.
    pub(super) fn pop_out_at(&mut self, id: PaneId, corner: Option<Corner>, window: &mut Window, cx: &mut Context<Self>) -> bool {
        match self.float_hand(id) {
            Hand::PopOut => {}
            Hand::Cannot(why) => {
                self.say_here(why.words().to_string(), true, cx);
                return false;
            }
            Hand::Return => return false,
        }
        let Some(ix) = self.tab_of_pane(id) else { return false };
        let tab = &self.tabs[ix];
        let tab_id = tab.id;
        let mut taken: Vec<Corner> = self.float.of(tab_id).iter().map(|float| float.corner).collect();
        let corner = match corner {
            Some(asked) => {
                if let Some(there) = self.float.of(tab_id).iter().find(|float| float.corner == asked).map(|float| float.pane) {
                    taken.push(asked);
                    let moved = model::free_corner(&taken);
                    if let Some(float) = self.float.get_mut(tab_id, there) {
                        float.corner = moved;
                    }
                }
                asked
            }
            None => model::free_corner(&taken),
        };
        let home = model::home_of(&tab.root, id).map(|(beside, side)| Home { beside, side, corner });
        // The float is the size of the tile it comes out of, read before the tile is taken out of the tree.
        let size = self.float_size_of_tile(id);
        let order = tab.root.leaves();
        let root = std::mem::replace(&mut self.tabs[ix].root, Node::Leaf(id));
        let Some(rest) = root.remove(id) else {
            self.tabs[ix].root = Node::Leaf(id);
            return false;
        };
        let tab = &mut self.tabs[ix];
        tab.root = rest;
        tab.zoomed = layout::keep_zoom(tab.zoomed, &tab.root);
        let remaining = tab.root.leaves();
        // The pane that grew into its place is the one it floats over; where it stood beside nobody, the one that was after it.
        let owner = home
            .map(|home| home.beside)
            .filter(|beside| remaining.contains(beside))
            .or_else(|| move_pane::focus_after(&order, id, &remaining, &[]))
            .unwrap_or(remaining[0]);
        let had_the_keyboard = tab.focused == id;
        self.float.add(tab_id, Float { pane: id, corner, size, owner, home, minimized: false });
        if had_the_keyboard {
            self.tabs[ix].focused = id;
        }
        self.after_float(window, cx);
        true
    }

    /// The float `id` goes back into its tab's split (`model::return_place`) and keeps the keyboard. Whether it did.
    pub(super) fn return_to_split(&mut self, id: PaneId, window: &mut Window, cx: &mut Context<Self>) -> bool {
        let Some(ix) = self.tab_of_pane(id) else { return false };
        if !self.dock_float(ix, id) {
            return false;
        }
        self.tabs[ix].focused = id;
        self.after_float(window, cx);
        true
    }

    /// The pane `id` was let go over `corner` of the tab in front (a drop on a corner zone of a pane): a float glides there, and changes
    /// places with the float that stood in it; a tiled pane pops out into it; a pane of another tab of the window joins this tab first. Whether
    /// the pane is a float of this tab afterwards.
    pub(super) fn float_to(&mut self, id: PaneId, corner: Corner, window: &mut Window, cx: &mut Context<Self>) -> bool {
        let Some(from) = self.tab_of_pane(id) else { return false };
        if from != self.active {
            let Some(target) = self.tabs.get(self.active).map(|tab| self.float.lead(tab)) else { return false };
            self.move_pane_to(id, Some(self.active), Place::Beside(target, Side::Right), false, window, cx);
            if self.tab_of_pane(id) != Some(self.active) {
                return false;
            }
        }
        match self.float_hand(id) {
            Hand::Return => {
                let tab = self.tabs[self.active].id;
                self.snap_float(tab, id, corner, cx);
                true
            }
            _ => self.pop_out_at(id, Some(corner), window, cx),
        }
    }

    /// The float `id` of the tab `tab` goes to `corner`, and the float that stood there takes the corner this one leaves. The drawing glides
    /// between the two places (`frame.rs` keeps where each float was drawn).
    fn snap_float(&mut self, tab: u64, id: PaneId, corner: Corner, cx: &mut Context<Self>) {
        let Some(was) = self.float.get(tab, id).map(|float| float.corner) else { return };
        if was == corner {
            return;
        }
        let there = self.float.of(tab).iter().find(|float| float.pane != id && float.corner == corner).map(|float| float.pane);
        if let Some(float) = there.and_then(|there| self.float.get_mut(tab, there)) {
            float.corner = was;
        }
        if let Some(float) = self.float.get_mut(tab, id) {
            float.corner = corner;
        }
        self.touch(cx);
        cx.notify();
    }

    /// The one hand for every door (the key, the head's button, the line of the menu, the palette): the pane pops out when it is tiled and
    /// returns when it is a float. A pane that cannot do either says why.
    pub(super) fn toggle_float(&mut self, id: PaneId, window: &mut Window, cx: &mut Context<Self>) -> bool {
        match self.float_hand(id) {
            Hand::Return => self.return_to_split(id, window, cx),
            _ => self.pop_out(id, window, cx),
        }
    }

    /// The same for the pane that has the keyboard.
    pub(super) fn toggle_float_focused(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(id) = self.tabs.get(self.active).map(|tab| tab.focused) {
            self.toggle_float(id, window, cx);
        }
    }

    /// `Move floating pane to the next corner`: the float that has the keyboard goes to the next corner of its tab, clockwise, and the float that stood there takes the corner it
    /// leaves, as when a float is let go over a corner (`snap_float`). It keeps the keyboard and the drawing glides. A pane that is not a float, and a float that is put away
    /// (it is not drawn, so there is nothing to move), is told so and stays as it is. Whether a float moved.
    pub(super) fn move_focused_float(&mut self, cx: &mut Context<Self>) -> bool {
        let Some((tab, id)) = self.tabs.get(self.active).map(|tab| (tab.id, tab.focused)) else { return false };
        let Some(corner) = self.float.get(tab, id).filter(|float| !float.minimized).map(|float| float.corner.next_clockwise()) else {
            self.say_here(tr!("Only a floating pane can be moved to another corner").to_string(), true, cx);
            return false;
        };
        self.snap_float(tab, id, corner, cx);
        true
    }

    fn after_float(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.focus_current(window, cx);
        self.touch(cx);
        cx.notify();
    }

    /// The float `id` of the tab at `ix` joins the tab's tree, beside the pane it floats over on the side it would go back to
    /// (`model::return_place`). The tab shows all its panes again when it was zoomed, as it does for a pane that is split in. Whether the pane
    /// was a float.
    pub(super) fn dock_float(&mut self, ix: usize, id: PaneId) -> bool {
        let Some(tab) = self.tabs.get(ix) else { return false };
        let Some(float) = self.float.get(tab.id, id).copied() else { return false };
        let tiled = tab.root.leaves();
        let owner = self.float.owner(tab, &float);
        // The box of the pane under it is known for the tab in front only: another tab splits across.
        let rect = (ix == self.active).then(|| self.layout.rect_of(owner)).flatten();
        let Some(Place::Beside(target, side)) = model::return_place(&float, &tiled, Some((owner, rect))) else {
            return false;
        };
        let tab = &mut self.tabs[ix];
        tab.root = std::mem::replace(&mut tab.root, Node::Leaf(id)).insert_leaf(target, id, side, 0.5);
        tab.zoomed = None;
        let tab_id = tab.id;
        self.float.take(tab_id, id);
        true
    }

    /// The pane `leaving` is the last tiled pane of the tab at `ix`, and the tab has floats: the first float docks beside it, so that the
    /// tab still has a tree when `leaving` is gone (closed, parked or moved away) and goes on with what floated.
    pub(super) fn dock_beside_last(&mut self, ix: usize, leaving: PaneId) {
        let Some(tab) = self.tabs.get(ix) else { return };
        if tab.root.leaves() != [leaving] {
            return;
        }
        // A float that is drawn docks first: one that was put away is not brought back for it unless it is all the tab has.
        let Some(first) = self.float.drawn(tab.id).next().or_else(|| self.float.of(tab.id).first()).map(|float| float.pane) else { return };
        self.dock_float(ix, first);
    }

    /// The float `id` of the tab at `ix` stops being one without joining the tree (it is going to the pile, or to be closed): the pane it
    /// floated over, which the keyboard goes back to, or the zoomed pane when the tab is zoomed (that tab draws no other tile, and the keyboard
    /// is never in a pane that is not drawn). None for a pane that was not a float.
    pub(super) fn float_left(&mut self, ix: usize, id: PaneId) -> Option<PaneId> {
        let tab = self.tabs.get(ix)?;
        let float = self.float.get(tab.id, id).copied()?;
        let owner = layout::keep_zoom(tab.zoomed, &tab.root).unwrap_or_else(|| self.float.owner(tab, &float));
        let tab_id = tab.id;
        self.float.take(tab_id, id);
        Some(owner)
    }
}
