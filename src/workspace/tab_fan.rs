//! The marks of a tab in the list at the side as a fan: one card for each pane, standing in a line and lying over one another, 7 points of each under the one before it, so that every card
//! shows more than a third of itself and any pane can be picked at once. They stand as they do at rest while the pointer is on them and while the keys have the row (A1572: nothing of a
//! row moves under the pointer or the keys), and spread apart only for files that are carried over the row, where each card is a place to drop them. The column of the cards is as wide as they lie
//! and never narrower than the widest fan of the list (`common_column`), so that the titles of the rows begin at one place whatever their marks are, and no letter of one is ever under a
//! card. Which panes have a card and where each stands is `sidebar::fan`; this draws the cards and says what a press on one does.

use super::*;
use crate::design::{self, Shaped};
use crate::mark::Status;
use crate::sidebar as model;
use crate::sidebar::fan;
use model::{PaneMark, Row};

/// How long the fan takes to open and to close: 180 ms, the time of the column it was chosen in.
const TIME: Duration = Duration::from_millis(180);

/// The room that the cards of a row keep among the ids of the window's elements: the first card of the tab with the number `n` is `n * DOORS`.
const DOORS: u64 = 16;

/// How open a row's fan is, and where it was going: an open fan that is let go of closes from where it is, without a jump, and the one that is pointed at again opens from there.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Fanning {
    open: bool,
    from: f32,
    at: Instant,
}

impl Fanning {
    pub(super) fn rest(now: Instant) -> Fanning {
        Fanning { open: false, from: 0.0, at: now }
    }

    /// How far open the fan is at `now`, from 0 (at rest) to 1 (spread). Where motion is not wanted (`moving` is false) it is where it is going, at once.
    pub(super) fn at(&self, now: Instant, moving: bool) -> f32 {
        let target = if self.open { 1.0 } else { 0.0 };
        if !moving {
            return target;
        }
        let done = (now.saturating_duration_since(self.at).as_secs_f32() / TIME.as_secs_f32()).clamp(0.0, 1.0);
        self.from + (target - self.from) * widgets::settle(done)
    }

    /// Whether it has got where it was going: nothing asks for another frame once it has.
    pub(super) fn settled(&self, now: Instant) -> bool {
        now.saturating_duration_since(self.at) >= TIME
    }

    /// Turns towards open or closed, from where it is now. Asking for what it is going to already changes nothing, so a frame that asks again does not start the time over.
    pub(super) fn aim(&mut self, open: bool, now: Instant, moving: bool) {
        if open == self.open {
            return;
        }
        self.from = self.at(now, moving);
        self.open = open;
        self.at = now;
    }
}

/// What a row's fan is doing in the frame that is being drawn: how open it is, which pane the keyboard has among its cards, and which of the row's marks have a card.
pub(super) struct FanState {
    /// How far open, from 0 to 1.
    pub(super) open: f32,
    /// Files carried from a file manager are over the row (set by the row, `sidebar.rs`): the fan opens for them, so that any card can be picked as the place to drop them.
    pub(super) files: Entity<bool>,
    /// The pane that the keyboard stands on while the row has the keyboard: this one has the ring, and the cards stay where they are.
    pub(super) keys: Option<u32>,
    /// The marks of the row that have a card, as places in its `marks`, in the order of the tab.
    pub(super) cards: Vec<usize>,
    /// Whether the fan is wanted open this frame: files are carried over it.
    pub(super) wanted: bool,
}

impl FanState {
    /// Whether the row has more than one card, which is when it has a fan at all.
    pub(super) fn is_fan(&self) -> bool {
        self.cards.len() >= 2
    }
}

/// The marks of a row: its own, or, for a row that was made with none, the one card that its face is (the tab of a program that has no panes to tell of).
fn marks_of(row: &Row) -> Vec<PaneMark> {
    if !row.marks.is_empty() {
        return row.marks.clone();
    }
    vec![PaneMark { pane: 0, face: row.face.clone(), tint: row.tint, status: None, said: String::new(), focused: true, lead: true, colour: row.colour }]
}

/// The marks of a tab of another computer: the cards of its panes as they lie at rest in a row of this computer's list, with no fan to open. The row is one press that opens the tab there, so
/// no card has a press of its own and no tip, and the pane that has the keyboard there is not told from the others (the row does not know which of its cards the other window's keys stand on).
/// `common` is the width of the column of marks that every row of the list keeps (`common_column`).
pub(super) fn resting_marks(row: &Row, status: Option<Status>, number: Option<gpui_kit::AnyElement>, common: f32, theme: Theme) -> gpui_kit::AnyElement {
    let marks = marks_of(row);
    let cards = fan::shown(&marks, fan::cards(marks.len()));
    let is_fan = cards.len() >= 2;
    let place = fan::card_place();
    let mut number = number;
    let drawn = cards.iter().enumerate().rev().map(|(slot, at)| {
        let mark = &marks[*at];
        let dot = if mark.lead || !is_fan { status } else { mark.status };
        let card = tab_pulse::tile_at(place, mark.tint, mark.face.clone(), dot, theme, ("side-mark", row.tab * DOORS + slot as u64), mark.colour, false, None);
        let card = card.when_some(if slot == 0 { number.take() } else { None }, |card, number| card.child(number));
        div().absolute().left(px(fan::left(slot, 0.0))).top(px(0.0)).w(px(fan::MARK)).h(px(fan::MARK)).child(card)
    });
    let place_ix = row.place;
    let width = fan::width(cards.len(), 0.0);
    let pile = probe::named(div().relative().flex_none().w(px(width)).h(px(fan::MARK)).children(drawn.collect::<Vec<_>>()), move || format!("side-pile-{place_ix}"));
    div().flex_none().w(px(common.max(width))).h(px(fan::MARK)).child(pile).into_any_element()
}

/// How wide the column of the marks is for every row of a list: as wide as the widest pile that any of them draws at rest (`fan::common_width`), so that the titles of a tab of one pane and of a
/// stack, and the lines under them, begin at one place (A1572). Rows with no panes to tell of draw one card, as `marks_of` says.
pub(super) fn common_column<'a>(rows: impl IntoIterator<Item = &'a Row>) -> f32 {
    fan::common_width(rows.into_iter().map(|row| marks_of(row).len()))
}

impl Workspace {
    /// A step of the left or the right arrow among the cards of the row of the tab at `ix`: the keys move to the next pane (`forward`) or the one before, from the pane they stand on
    /// (the one that has the keyboard in the tab until a step was made). It says whether the row has a fan to step in; a row of one card leaves the key to others.
    pub(super) fn step_fan_pick(&mut self, ix: usize, forward: bool, cx: &mut Context<Self>) -> bool {
        let Some(tab_id) = self.tabs.get(ix).map(|tab| tab.id) else { return false };
        let rows = self.sidebar_rows(cx);
        let Some(row) = rows.iter().find(|row| row.tab == tab_id) else { return false };
        let marks = marks_of(row);
        let cards = fan::shown(&marks, fan::cards(marks.len()));
        if cards.len() < 2 {
            return false;
        }
        let panes: Vec<u32> = cards.iter().map(|at| marks[*at].pane).collect();
        let from = self.areas.pick_pane().filter(|pane| panes.contains(pane)).or_else(|| cards.iter().map(|at| &marks[*at]).find(|mark| mark.focused).map(|mark| mark.pane));
        self.areas.set_pick_pane(fan::stepped(&panes, from, forward));
        cx.notify();
        true
    }

    /// What the fan of `row` is doing in this frame. It is aimed first and read after, so that the frame that opens it is already a step on its way, and it asks for the next frame only
    /// while it is on its way: nothing is drawn for a fan that stands still.
    pub(super) fn fan_state(&self, row: &Row, menu_open: bool, window: &mut Window, cx: &mut Context<Self>) -> FanState {
        let marks = marks_of(row);
        let cards = fan::shown(&marks, fan::cards(marks.len()));
        let files = window.use_keyed_state(("side-fan-files", row.tab), cx, |_, _| false);
        // Files that were carried over the cards are not once the drag is over.
        if !cx.has_active_drag() && *files.read(cx) {
            files.update(cx, |files, _| *files = false);
        }
        // The keys have the row while its ring is on (`rail_ring_on`): the pane the keys stand on has the ring, and the cards stay where they are.
        let keys = self.rail_ring_on(row.tab, window, cx).then(|| {
            let panes: Vec<u32> = cards.iter().map(|at| marks[*at].pane).collect();
            self.areas.pick_pane().filter(|pane| panes.contains(pane)).or_else(|| cards.iter().map(|at| &marks[*at]).find(|mark| mark.focused).map(|mark| mark.pane))
        });
        let keys = keys.flatten();
        let is_fan = cards.len() >= 2;
        let carrying = cx.has_active_drag() && *files.read(cx);
        // Open for files that are carried over the row and for nothing else (A1572): the pointer and the keys never move a mark, a title or a hit target of a row.
        let wanted = is_fan && !menu_open && carrying;
        let (now, moving) = (widgets::now(), widgets::moves());
        let fanning = window.use_keyed_state(("side-fanning", row.tab), cx, move |_, _| Fanning::rest(now));
        fanning.update(cx, |fanning, _| fanning.aim(wanted, now, moving));
        let state = *fanning.read(cx);
        if moving && !state.settled(now) && !widgets::step_mode() {
            window.request_animation_frame();
        }
        FanState { open: state.at(now, moving), files, keys, cards, wanted }
    }

    /// The mark of a row: the cards of its panes in one line. A tab of one pane is one card and nothing else of this; from two panes the cards lie over one another, 7 points of each
    /// under the one before it, and spread apart (3 points between two) only while files are carried over the row. Every card is the pane's own: its picture, its dot, and a press
    /// that brings that pane to the keyboard. The card of the pane that has the keyboard in the tab in front (`picked`) is the one that is told from the others, in the colour of the
    /// text; the pane that speaks for the tab has the dot that the row says. While the icon hops (`tab_bounce`) the whole mark is up by `lift` points.
    #[allow(clippy::too_many_arguments)]
    pub(super) fn side_fan(
        &self,
        row: &Row,
        state: &FanState,
        status: Option<Status>,
        number: Option<gpui_kit::AnyElement>,
        lift: f32,
        in_front: bool,
        shown: Option<crate::progress::Shown>,
        picked: bool,
        menu_open: bool,
        cx: &mut Context<Self>,
    ) -> gpui_kit::AnyElement {
        let theme = self.theme;
        let marks = marks_of(row);
        let (ix, id, count) = (row.place, row.tab, state.cards.len());
        let is_fan = state.is_fan();
        // The column of the cards is as wide as they lie this frame, and never narrower than the widest of the list, which is what the title stands after.
        let column = fan::width(count, state.open);
        let common = self.sidebar.column.get().max(column);
        // The box that holds the cards is as wide as the fan is going to be, so that a card that moves out from under a carried file does not close the fan it was opened by.
        let reach = fan::width(count, if state.wanted { 1.0 } else { 0.0 });
        let mut number = number;
        // The back card is drawn first, so that every card lies over the one after it.
        let cards = state.cards.iter().enumerate().rev().map(|(slot, at)| {
            let mark = &marks[*at];
            let first = slot == 0;
            // The pane that speaks for the tab says what the row says (its dot, the pie of its number); the others say their own.
            let (dot, pie) = if mark.lead || !is_fan { (status, shown) } else { (mark.status, None) };
            let place = fan::card_place();
            let beat = ("side-mark", id * DOORS + slot as u64);
            let contrast = picked && mark.focused;
            let card = if contrast {
                tab_pulse::tile_contrast_at(place, mark.tint, mark.face.clone(), dot, theme, beat, mark.colour, in_front, pie)
            } else {
                tab_pulse::tile_at(place, mark.tint, mark.face.clone(), dot, theme, beat, mark.colour, in_front, pie)
            };
            // While Cmd is held the number of the key that goes to the tab hangs out of the first card's corner (`tab_numbers`). The cards are drawn from the back, so the number is
            // taken only when the first one comes: taking it at the back card would lose it.
            let card = card.when_some(if first { number.take() } else { None }, |card, number| card.child(number));
            let pane = mark.pane;
            let said = mark.said.clone();
            let ring = state.keys == Some(mark.pane);
            let door = div()
                .id(("side-mark", id * DOORS + slot as u64))
                .absolute()
                .left(px(fan::left(slot, state.open)))
                .top(px(0.0))
                .w(px(fan::MARK))
                .h(px(fan::MARK))
                .rounded_by(place.corner)
                .when(ring, |door| door.shadow(design::focus_ring(&theme)))
                .when(is_fan, |door| {
                    door.cursor_pointer()
                        // What the pane is and how it is, for as long as the pointer rests on its card: a tip lies over the list and moves nothing.
                        .when(!menu_open, |door| door.tooltip(widgets::tip_of(said, None, theme)))
                        .on_click(cx.listener(move |this, event: &ClickEvent, window, cx| {
                            // A press with Shift or Cmd chooses tabs, which is the row's (`click_tab`): only a plain press brings a pane.
                            let keys = event.modifiers();
                            if keys.shift || keys.platform || keys.control || keys.alt {
                                return;
                            }
                            cx.stop_propagation();
                            this.chosen.clear();
                            this.idle_seen_tab(ix, cx);
                            this.select_tab_at(ix, window, cx);
                            this.focus_pane(pane, window, cx);
                        }))
                })
                .child(card);
            probe::named(door, move || format!("side-mark-{ix}-{slot}")).into_any_element()
        });
        // Where files carried over the cards would go, one zone for each card (`tab_draft::zone`): they never lie over one another, so the one that lights is the one that takes the drop.
        let zones = state.cards.iter().enumerate().filter(|_| is_fan).map(|(slot, at)| {
            let (left, width) = tab_draft::zone(slot, state.open);
            let zone = div().id(("side-drop", id * DOORS + slot as u64)).absolute().left(px(left)).top(px(0.0)).w(px(width)).h(px(fan::MARK)).rounded_by(fan::card_place().corner);
            probe::named(self.files_target(zone, tab_draft::Aim::card(id, marks[*at].pane), cx), move || format!("side-drop-{ix}-{slot}")).into_any_element()
        });
        let cluster = div()
            .id(("side-fan", id))
            .absolute()
            .top_0()
            .left_0()
            .w(px(reach))
            .h(px(fan::MARK))
            .children(cards.collect::<Vec<_>>())
            .children(zones.collect::<Vec<_>>());
        // The pile has a name of its own, which a script reads where it ends; the box round it is the column that every title of the list stands after.
        let pile = probe::named(
            div().relative().flex_none().w(px(column)).h(px(fan::MARK)).when(lift > 0.0, |mark| mark.top(px(-lift))).child(probe::named(cluster, move || format!("side-fan-{ix}"))),
            move || format!("side-pile-{ix}"),
        );
        div().flex_none().w(px(common)).h(px(fan::MARK)).child(pile).into_any_element()
    }
}
