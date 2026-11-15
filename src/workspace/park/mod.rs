//! Parking a pane: it leaves its tab and its program runs on. It stands as a chip in a row along the foot of the panes (`pile.rs`, the numbers `foot.rs`'s;
//! it was a card in a pile before `design44_park_calm`) and is dealt back by a key, by a click, or by dropping its chip where it should stand (Tern 0.6 to
//! 0.9: the study `research18_tern_tabs_panes`).
//!
//! The pane stays in `Workspace::panes` (so the rail, the Board, ⌘J and the tools of a Manager find it by its number, as they find any pane)
//! and on the server, which is told that it is parked (`Request::Park`) so that a second window skips it when it comes up. A parked pane
//! belongs to no tab: it is saved as a tab of one pane in `State::parked`, and the saved layout puts it back in the pile. The name is
//! `parked_panes`, not "parked", because the Board's lanes (`ship.rs`) and the Thread's list (`chat_ui/list_slots.rs`) already use that word
//! for other things.

use super::*;
use crate::layout::{Place, Side};

pub(super) mod foot;
pub(super) mod ghost;
mod hand;
mod pile;
pub(super) mod plan;

use plan::CardState;

/// The cards fanned over the panes (`hand.rs`): one is picked, and the keyboard is in the hand while it is open.
pub(super) struct Hand {
    pub focus: FocusHandle,
    /// The place in `Workspace::parked_panes` of the card that is picked.
    pub picked: usize,
    /// The card under the pointer, which rises a little.
    pub pointed: Option<PaneId>,
    /// Which opening it is: the cards come from the pile to their places once for each.
    pub opening: u64,
}

/// What the window knows of the pile and the hand besides which panes are parked. None of it is saved.
#[derive(Default)]
pub(super) struct Park {
    pub hand: Option<Hand>,
    /// When each card came to the pile and which parking it was (a pane that is parked twice comes twice).
    pub arrived: HashMap<PaneId, (Instant, u64)>,
    /// The next number for `arrived` and for the openings of the hand.
    pub serial: u64,
    /// The pointer is over the pile: it stands clear of what is under it.
    pub pointed: bool,
    /// The chip that is under the pointer, which rises a little (a hover can paint a thing but cannot move it, so the window keeps which one it is).
    pub hot: Option<PaneId>,
    /// The pile stands clear until this time after a card came, so that the person sees where it went.
    pub clear_until: Option<Instant>,
    /// A carried pane is over the slot, since when; or it left, since when (None before it was ever over).
    pub pocket: Option<(bool, Instant)>,
}

impl Park {
    /// A chip came to the row now: it rises into place (`DROP_IN`) and the row stands clear for a moment.
    fn comes(&mut self, id: PaneId) {
        self.serial += 1;
        let now = widgets::now();
        self.arrived.insert(id, (now, self.serial));
        self.clear_until = Some(now + CLEAR_FOR);
    }
}

/// How long the pile stands clear after a card came to it.
pub(super) const CLEAR_FOR: Duration = Duration::from_millis(1500);

impl Workspace {
    /// Whether the pane is parked.
    pub(super) fn is_parked(&self, id: PaneId) -> bool {
        self.parked_panes.contains(&id)
    }

    /// `Park pane`: the pane that has the keyboard.
    pub(super) fn park_focused(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(id) = self.tabs.get(self.active).map(|tab| tab.focused) else {
            return;
        };
        self.park.hand = None;
        self.park_pane(id, window, cx);
    }

    /// The pane `id` leaves its tab and goes to the pile. Its split closes up (the pane that was after it has the keyboard, else the one
    /// before it), or its tab goes when it was the only pane, which is not a closing: nothing is lost, and the tab is not kept to be
    /// reopened. A window that has no tab left opens a fresh one. Whether it was parked is the answer.
    pub(super) fn park_pane(&mut self, id: PaneId, window: &mut Window, cx: &mut Context<Self>) -> bool {
        if self.parked_panes.contains(&id) || !self.panes.contains_key(&id) {
            return false;
        }
        // The pile keeps cards of programs; the browser's pane has the window's one page, which a card of the pile does not draw (`browser_view::pane`).
        if self.is_browser_pane(id) {
            self.say_here("The Browser stays in its tab".to_string(), true, cx);
            return false;
        }
        let Some(ix) = self.tab_of_pane(id) else {
            return false;
        };
        // A float is in no tree: parking it only ends its floating, and the keyboard goes back to the pane it floated over. The last tiled
        // pane of a tab that has floats docks the first float first, so that the tab goes on.
        let floated_over = self.float_left(ix, id);
        if floated_over.is_none() {
            self.dock_beside_last(ix, id);
        }
        let order = self.tabs[ix].root.leaves();
        let root = std::mem::replace(&mut self.tabs[ix].root, Node::Leaf(id));
        let mut fresh_tab = false;
        match root.remove(id) {
            Some(rest) => {
                let tab = &mut self.tabs[ix];
                tab.root = rest;
                tab.zoomed = layout::keep_zoom(tab.zoomed, &tab.root);
                if tab.focused == id {
                    let remaining = tab.root.leaves();
                    tab.focused = floated_over
                        .filter(|owner| remaining.contains(owner))
                        .or_else(|| move_pane::focus_after(&order, id, &remaining))
                        .unwrap_or(remaining[0]);
                }
            }
            None => {
                let removed = self.tabs.remove(ix);
                self.browser.open_tabs.remove(&removed.id);
                self.float.forget_tab(removed.id);
                if self.tabs.is_empty() {
                    fresh_tab = true;
                } else if self.active > ix || self.active >= self.tabs.len() {
                    self.active = self.active.saturating_sub(1).min(self.tabs.len() - 1);
                }
            }
        }
        self.parked_panes.push(id);
        self.park.comes(id);
        self.session.set_parked(id, true);
        if fresh_tab {
            let dir = self.panes.get(&id).and_then(|pane| pane.terminal.read(cx).cwd.clone()).or_else(start_directory);
            self.open_tab(dir, None, window, cx);
        }
        self.pile_steps_back_later(cx);
        self.focus_current(window, cx);
        self.touch(cx);
        cx.notify();
        true
    }

    /// The parked pane `id` is dealt into the tab in front, to the right of the pane that has the keyboard there, and the keyboard goes
    /// to it: what `unpark` does in Tern, "into the current tab beside its focused block".
    pub(super) fn deal_back(&mut self, id: PaneId, window: &mut Window, cx: &mut Context<Self>) -> bool {
        match self.tabs.get(self.active).map(|tab| self.float.lead(tab)) {
            Some(target) => self.deal_parked(id, Some(self.active), Place::Beside(target, Side::Right), window, cx),
            None => self.deal_parked(id, None, Place::Alone, window, cx),
        }
    }

    /// The parked pane `id` put where a drop says: into the tab at `to` against a side of a pane or in the place of a pane (which goes to the
    /// pile then, as the newest card), or into a tab of its own. Only the arrangement changes: the program in the pane was running all along.
    pub(super) fn deal_parked(&mut self, id: PaneId, to: Option<usize>, place: Place, window: &mut Window, cx: &mut Context<Self>) -> bool {
        let Some(at) = self.parked_panes.iter().position(|card| *card == id) else {
            return false;
        };
        if !self.panes.contains_key(&id) {
            self.parked_panes.remove(at);
            return false;
        }
        let mut sent_back = None;
        match (to.filter(|ix| *ix < self.tabs.len()), place) {
            (Some(ix), Place::Beside(..) | Place::Swap(_)) => {
                // A card is a tab of one pane: moving it is the move of that pane, which ends the one-pane tab it stands for.
                let Ok(moved) = layout::move_pane(&Node::Leaf(id), Some(&self.tabs[ix].root), id, place, true) else {
                    return false;
                };
                let tab = &mut self.tabs[ix];
                tab.root = moved.to;
                tab.focused = id;
                tab.zoomed = match place {
                    Place::Swap(target) => {
                        sent_back = Some(target);
                        layout::keep_zoom(tab.zoomed.map(|zoomed| if zoomed == target { id } else { zoomed }), &tab.root)
                    }
                    // A tab that had a pane zoomed shows all of its panes again, the one that came among them.
                    _ => None,
                };
                self.active = ix;
                self.scroll_to_tab(ix);
            }
            _ => {
                let pinned = self.tabs.iter().take_while(|tab| tab.pinned).count();
                let place = (self.active + 1).max(pinned).min(self.tabs.len());
                let tab = self.next_tab;
                self.next_tab += 1;
                self.tabs.insert(place, Tab { id: tab, root: Node::Leaf(id), focused: id, name: None, kept_with: None, pinned: false, zoomed: None });
                self.active = place;
                self.arrived = Some(tab);
                self.scroll_to_tab(place);
            }
        }
        self.forget_parked(id);
        self.session.set_parked(id, false);
        if let Some(target) = sent_back {
            self.parked_panes.push(target);
            self.park.comes(target);
            self.session.set_parked(target, true);
            self.pile_steps_back_later(cx);
        }
        // It is in front of the person now: what rang while it was away has been seen, and its history comes back.
        if let Some(pane) = self.panes.get_mut(&id) {
            pane.attention = false;
        }
        self.tune_history(cx);
        self.report_attention(cx);
        self.focus_current(window, cx);
        self.touch(cx);
        cx.notify();
        true
    }

    /// The parked pane `id` is dropped from the list (it was dealt back, closed, or ended). Whether it was in it is the answer.
    pub(super) fn forget_parked(&mut self, id: PaneId) -> bool {
        let Some(at) = self.parked_panes.iter().position(|card| *card == id) else {
            return false;
        };
        self.parked_panes.remove(at);
        self.park.arrived.remove(&id);
        if self.park.hot == Some(id) {
            self.park.hot = None;
        }
        if self.parked_panes.is_empty() {
            self.park.hand = None;
            self.park.pointed = false;
        } else if let Some(hand) = &mut self.park.hand {
            hand.picked = hand.picked.min(self.parked_panes.len() - 1);
        }
        true
    }

    /// A parked pane is closed, or has ended, or another window closed it: the program is ended and the card is gone.
    pub(super) fn close_parked(&mut self, id: PaneId, cx: &mut Context<Self>) -> bool {
        if !self.forget_parked(id) {
            return false;
        }
        self.drop_pane(id, cx);
        self.touch(cx);
        cx.notify();
        true
    }

    /// ⌃⇧↑: the hand opens over the panes when it is shut, and is put away when it is open.
    pub(super) fn toggle_hand(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.park.hand.is_some() {
            self.close_hand(window, cx);
        } else {
            self.open_hand(window, cx);
        }
    }

    /// The cards of the parked panes are fanned over the panes, the newest picked, and the keyboard is in the hand. With none parked, the
    /// window says so.
    pub(super) fn open_hand(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.parked_panes.is_empty() {
            // The keys are the key map's: a Mac says them as it always has, and a PC says the ones that the window binds there, or nothing where a person took them away.
            let note = match crate::keymap::live::keys_or("park-pane", "⌃⇧↓") {
                Some(keys) => format!("No panes are parked: {keys} parks the one you are in"),
                None => "No panes are parked".to_string(),
            };
            self.say_here(note, false, cx);
            return;
        }
        if self.park.hand.is_some() {
            return;
        }
        let focus = cx.focus_handle();
        window.focus(&focus, cx);
        self.park.serial += 1;
        self.park.hand = Some(Hand { focus, picked: plan::first_pick(self.parked_panes.len()), pointed: None, opening: self.park.serial });
        cx.notify();
    }

    /// The hand is put away and the keyboard goes back to the pane that had it.
    pub(super) fn close_hand(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.park.hand.take().is_some() {
            self.focus_current(window, cx);
            cx.notify();
        }
    }

    /// The card that is picked is dealt back.
    pub(super) fn deal_picked(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(id) = self.park.hand.as_ref().and_then(|hand| self.parked_panes.get(hand.picked).copied()) else {
            return;
        };
        self.park.hand = None;
        self.deal_back(id, window, cx);
    }

    /// What the harness is told of the row: how many panes are parked and how many chips are drawn, how each stands, and the hand. A window
    /// that parked nothing says nothing.
    pub(super) fn park_report(&self, cx: &gpui_kit::App) -> String {
        if self.parked_panes.is_empty() && self.park.hand.is_none() {
            return String::new();
        }
        let (drawn, more) = foot::drawn(self.parked_panes.len());
        let mut out = format!("parked: {} (drawn {drawn}, more {more})\n", self.parked_panes.len());
        for id in &self.parked_panes {
            let state = self.cards(&[*id], cx).first().map(|card| card.state.id()).unwrap_or("none");
            out.push_str(&format!("    parked pane {id}: {state} \"{}\"\n", self.pane_name(*id, cx)));
        }
        if let Some(hand) = &self.park.hand {
            out.push_str(&format!("hand: open, picked {} of {}\n", hand.picked + 1, self.parked_panes.len()));
        }
        out
    }

    /// What a pane's card says: its colour by how it stands (the rail's own reading), the tile of its agent, its name, and a line of what it
    /// said. Cards are made for the panes that are in the pile only.
    pub(super) fn cards(&self, which: &[PaneId], cx: &gpui_kit::App) -> Vec<Card> {
        let agents = self.agents(cx);
        let badges = self.badges(which, &agents);
        which
            .iter()
            .filter_map(|id| {
                let badge = badges.iter().find(|badge| badge.pane == *id)?;
                let status = badge.status();
                Some(Card {
                    id: *id,
                    name: self.pane_name(*id, cx),
                    said: badge.said.clone(),
                    state: CardState::of(status),
                    // The dot of the card follows the grid's Mark column; the card's colour is how the pane stands, whatever is drawn.
                    status: crate::notify::marks::keep(status),
                    tint: badge.tint,
                    face: badge.face.clone(),
                })
            })
            .collect()
    }
}

/// What one card shows (see `Workspace::cards`).
pub(super) struct Card {
    pub id: PaneId,
    pub name: String,
    pub said: String,
    pub state: CardState,
    pub status: Option<mark::Status>,
    pub tint: widgets::Tint,
    pub face: widgets::Face,
}
