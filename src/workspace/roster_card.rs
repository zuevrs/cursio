//! The roster of a Terminal Manager's helpers, in the head of its pane (`design38_helpers_fold`, plan T2). A Manager that shows its own screen has no field to hang the roster
//! over (the Thread has: `chat_ui/family_bar.rs`), so its head says how many helpers it has and how many of them ask, in one chip after its crown, and a press opens the same list as a
//! card under the head: each helper in the order of need (what asks, what failed, what finished, what carries on), with its words, its Open, its Stop, and the door that its tab
//! has (`Beside` brings it into the Manager's tab, `To tab` takes it out of it: `helper_doors.rs`), and `Close done` in the card's head for two that are done. The rows are the
//! ones the Thread's roster has, made from the same `family::Bar`, so the two forms of a Manager say the same words.
//!
//! The chip stands at rest only while a helper asks (`pane_view::AtRest`'s rule for what asks: the head is drawn whole then), and is drawn with the pointer otherwise. Where the head has
//! no room for it the pane's menu has a line that opens the card.

use super::nest_rows::helpers_words;
use super::panes::{CardHead, PaneHudPopover, hud_card, pane_hud_popover, set_pane_hud_popover};
use super::*;
use crate::design;
use crate::design::card as anatomy;
use crate::family::{self, Door};
use crate::{agent_row, mark};
use crate::design::{Form, Shaped};

/// What the chip takes besides its letters: the padding of the pill (7 each side) and the gap before the number of what asks.
pub(super) const ROSTER_BASE: f32 = 20.0;
/// The most letters of the chip's words that are counted.
pub(super) const ROSTER_LETTERS: usize = 22;
/// How wide the card of the roster is, at most: wide enough for the head to say how the helpers stand beside `Close done`.
pub(super) const ROSTER_CARD_WIDTH: f32 = 480.0;
/// What a row's door takes: its word at the size of the sub line and the room round it.
const DOOR_ROOM: f32 = 56.0;
/// What a door does when it is pressed: it moves the helper's pane.
type DoorPress = fn(&mut Workspace, PaneId, &mut Window, &mut Context<Workspace>);

/// What the head's chip says of a Terminal Manager's helpers: how many it has in this window and how many of them ask the person something.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(super) struct HelperCount {
    pub helpers: usize,
    pub asking: usize,
}

impl HelperCount {
    /// How many letters the chip's words have, for the width arithmetic of the head: the count in words, and the dot and the number of those that ask.
    pub(super) fn letters(self) -> usize {
        let words = helpers_words(self.helpers).chars().count();
        if self.asking > 0 { words + 2 + self.asking.to_string().len() } else { words }
    }
}

/// The names of the card and of its rows, which a pane that is not showing the card does not have: a script's `ctl` clicks the middle of a control's last drawn box.
pub(super) fn forget_names(id: PaneId) {
    for what in ["popover", "head", "close", "close-done"] {
        probe::forget_exact(&format!("pane-roster-{what}-{id}"));
    }
    for what in ["row", "open", "stop", "beside", "to-tab"] {
        probe::forget_named(&format!("pane-roster-{what}-{id}-"));
    }
}

impl Workspace {
    /// What the head of the pane `id` says of its helpers: none for a pane that is no Manager, that shows a Thread (its roster is the card over the field) or that has begun nothing in this
    /// window.
    pub(super) fn head_roster(&self, id: PaneId, cx: &gpui_kit::App) -> Option<HelperCount> {
        let pane = self.panes.get(&id)?;
        if pane.shows_chat() || !self.session.is_manager(id) {
            return None;
        }
        let started = self.started_by(id);
        if started.is_empty() {
            return None;
        }
        let agents = self.agents(cx);
        // The count is the one the Board and the tabs make: what the queue of asks says of a pane has the last word (`rail::look_by_queue`).
        let asking = started
            .iter()
            .filter(|helper| {
                agents.iter().any(|agent| agent.key.1 == **helper && rail::look_by_queue(agent.look, self.queue_view.get(*helper)) == rail::Look::Waiting)
            })
            .count();
        Some(HelperCount { helpers: started.len(), asking })
    }

    /// The Managers in the tab at `ix`, each with the helpers of it that are done now: what the tab's line `Close done workers` closes. A Manager with none done is not listed.
    pub(super) fn done_helpers_of_tab(&self, ix: usize, cx: &gpui_kit::App) -> Vec<(PaneId, Vec<u32>)> {
        let Some(tab) = self.tabs.get(ix) else {
            return Vec::new();
        };
        let mut ids = vec![tab.focused];
        ids.extend(self.float.panes(tab).into_iter().filter(|id| *id != tab.focused));
        ids.into_iter()
            .filter(|id| self.session.is_manager(*id))
            .map(|manager| (manager, self.chat_family(manager, cx).done_panes()))
            .filter(|(_, done)| !done.is_empty())
            .collect()
    }

    /// The chip in the head of a Terminal Manager: `3 helpers`, and where some ask a dot and how many. A press opens the card of the roster, and a second press puts it away. It comes with
    /// the pointer on the head (`group`) like the rest of the head, and is drawn at rest where `kept` says so (a helper asks).
    pub(super) fn roster_chip(&self, id: PaneId, count: HelperCount, group: &SharedString, kept: bool, cx: &mut Context<Self>) -> gpui_kit::AnyElement {
        let theme = self.theme;
        let quiet = design::quiet(&theme);
        let open = pane_hud_popover() == Some(PaneHudPopover::Roster(self.hud_key(id)));
        let asking = (count.asking > 0).then(|| {
            div()
                .flex_none()
                .flex()
                .items_center()
                .gap(px(controls::XS))
                .child(widgets::dot(theme.waiting, 7.0))
                .child(div().text_color(mark::Status::Needs.word_colour(theme)).child(SharedString::from(count.asking.to_string())))
        });
        super::pane_view::seen(super::pane_view::with_head(probe::named(
            div()
                .id(("pane-roster", id))
                .flex_none()
                .h(px(18.0))
                .px(px(7.0))
                .flex()
                .items_center()
                .gap(px(5.0))
                .shaped(Form::Chip)
                .cursor_pointer()
                .bg(if open { quiet.pressed } else { quiet.fill })
                .map(|chip| crate::controls::fade_fill_with_press(chip, quiet.hover))
                .active(move |style| style.bg(quiet.pressed))
                .text_size(px(11.0))
                .text_color(theme.text_dim)
                .when(!open, |chip| chip.tooltip(widgets::tip(tr!("Workers"), Some(tr!("The workers it started. A press opens the list")), None, theme)))
                .on_click(cx.listener(move |this, event: &ClickEvent, _, cx| {
                    cx.stop_propagation();
                    // The press of this click was beside the card and put it away: the chip does not put it back.
                    if let ClickEvent::Mouse(click) = event
                        && super::panes::press_put_card_away(&this.hud_key(id), click.down.position)
                    {
                        return;
                    }
                    this.toggle_pane_roster_popover(id, cx);
                }))
                .child(div().whitespace_nowrap().child(SharedString::from(helpers_words(count.helpers))))
                .children(asking),
            move || format!("pane-roster-{id}"),
        ), group, kept))
    }

    /// Opens the card of the roster on the pane `id`, or puts it away where it is open (the chip's press, and the pane's menu line).
    pub(super) fn toggle_pane_roster_popover(&mut self, id: PaneId, cx: &mut Context<Self>) {
        let key = self.hud_key(id);
        let next = if pane_hud_popover() == Some(PaneHudPopover::Roster(key.clone())) { None } else { Some(PaneHudPopover::Roster(key)) };
        set_pane_hud_popover(next);
        cx.notify();
    }

    /// The card of the roster of the Manager in pane `id`: the head says how the helpers stand, as the Thread's roster does, and has `Close done` for two that are done; a row for
    /// each helper under it. None when it has none any more (the caller puts the card away).
    pub(super) fn render_roster_popover(&self, id: PaneId, width: f32, cx: &Context<Self>) -> Option<gpui_kit::AnyElement> {
        let bar = self.chat_family(id, cx);
        if bar.kids.is_empty() {
            return None;
        }
        let theme = self.theme;
        // The room the words of a row have: the card less its own padding and the row's.
        let room = width - 2.0 * design::XS - 2.0 * design::SM;
        let rows: Vec<gpui_kit::AnyElement> = bar.kids.iter().map(|kin| self.roster_row(id, &bar, kin, room, cx)).collect();
        let done = bar.done_panes();
        let close_done = (done.len() >= 2).then(|| self.roster_close_done(id, done, cx));
        let head = CardHead { title: SharedString::from(bar.head()), line: None, end: close_done };
        let card = hud_card("pane-roster-popover", id, width, head, rows, &theme, cx);
        Some(probe::named(card, move || format!("pane-roster-popover-{id}")).into_any_element())
    }

    /// `Close done` in the head of the card: the helpers that are done when it is pressed close as each would by hand, and the Board keeps each with Bring back, so it asks nothing
    /// (`close_done_helpers`, the Thread's own button).
    fn roster_close_done(&self, manager: PaneId, done: Vec<u32>, cx: &Context<Self>) -> gpui_kit::AnyElement {
        let theme = self.theme;
        let tip = tr_n!(done.len(), "Close {n} done. It stays on the Board, with Bring back.", "Close {n} done. They stay on the Board, with Bring back.");
        probe::named(
            widgets::button(("pane-roster-close-done", manager as usize), tr!("Close done"), widgets::Kind::Quiet, theme)
                .px(px(anatomy::GAP))
                .text_size(px(anatomy::SUB))
                .text_color(theme.text_dim)
                .tab_stop(false)
                .tooltip(tip)
                .on_click(cx.listener(move |this, _: &ClickEvent, window, cx| {
                    cx.stop_propagation();
                    this.close_done_helpers(manager, &done, window, cx);
                })),
            move || format!("pane-roster-close-done-{manager}"),
        )
        .into_any_element()
    }

    /// The row of one helper in the card: its tile, its name, how it stands in a word, what it does under its name (for a pane that asks, what it asks), its door, Open and, where
    /// it is at work, Stop. The one row of an agent's panel (`agent_row`), as the Thread's roster draws it.
    fn roster_row(&self, manager: PaneId, bar: &family::Bar, kin: &family::Kin, room: f32, cx: &Context<Self>) -> gpui_kit::AnyElement {
        let theme = self.theme;
        let pane = kin.pane;
        let event = bar.event_of(kin, None);
        let live = matches!(kin.look, rail::Look::Working | rail::Look::Waiting);
        let hover = family::row_tip(&event, kin.said.as_deref());
        let name = |what: &str| format!("pane-roster-{what}-{manager}-{pane}");
        let open = probe::named(
            agent_row::action_button(("pane-roster-open", pane as usize), agent_row::open_mark, tr!("Open"), None, theme).on_click(cx.listener(move |this, _: &ClickEvent, window, cx| {
                cx.stop_propagation();
                this.reveal(pane, window, cx);
            })),
            { let named = name("open"); move || named.clone() },
        )
        .into_any_element();
        let stop = live.then(|| {
            probe::named(
                agent_row::action_button(("pane-roster-stop", pane as usize), controls::stop_mark, tr!("Stop"), Some(mark::Status::Failed.word_colour(theme)), theme).on_click(cx.listener(
                    move |this, _: &ClickEvent, _, cx| {
                        cx.stop_propagation();
                        this.interrupt_pane(pane, cx);
                    },
                )),
                { let named = name("stop"); move || named.clone() },
            )
            .into_any_element()
        });
        let door = bar.door_of(pane).map(|door| {
            let (what, press): (&'static str, DoorPress) = match door {
                Door::Beside => ("beside", Workspace::bring_beside),
                Door::ToTab => ("to-tab", Workspace::break_pane_out),
            };
            probe::named(
                widgets::button(("pane-roster-door", pane as usize), door.word(), widgets::Kind::Quiet, theme)
                    .px(px(anatomy::GAP))
                    .text_size(px(anatomy::SUB))
                    .text_color(theme.text_dim)
                    .tab_stop(false)
                    .tooltip(door.tip())
                    .on_click(cx.listener(move |this, _: &ClickEvent, window, cx| {
                        cx.stop_propagation();
                        press(this, pane, window, cx);
                    })),
                { let named = name(what); move || named.clone() },
            )
            .into_any_element()
        });
        // The words of the row, and the room they have: the row less its mark, the gaps, the dot before its word and its buttons. The state word and the age give way to the name where
        // there is none, and then the tile says how the pane stands in its own colour.
        let (word, says) = event.row_words(kin.said.as_deref());
        let mut row = agent_row::Row::standing(kin.name.clone(), event.look(), false);
        row.word = Some(word);
        row.held = kin.held;
        // What a pane that asks asks is the line under its name, as what the others do is: the full words are the row's tip, the answer is given in the pane (Open) and the Thread's
        // roster has the place for it.
        let asked = (event == family::Event::Asking).then(|| kin.said.as_deref().map(str::trim).filter(|said| !said.is_empty()).map(str::to_string)).flatten();
        row.says = asked.or(says);
        let for_the_mark = row.status;
        row.status = mark::Status::of(event.look(), event.look() == rail::Look::Done);
        row.dot = true;
        // Where a row has a door, Stop keeps its room when the helper is not at work, so that the doors and the Opens of the rows stand in columns.
        let stop_room = door.is_some() && stop.is_none();
        let words_room = room
            - agent_row::MARK
            - 2.0 * anatomy::GAP
            - agent_row::BUTTON * (1 + usize::from(stop.is_some() || stop_room)) as f32
            - agent_row::DOT_ROOM
            - if door.is_some() { DOOR_ROOM } else { 0.0 };
        let word_shown = agent_row::lines(&row, words_room).word.is_some();
        let status = (!word_shown).then_some(for_the_mark).flatten();
        let tone = crate::rail_ui::tone(event.look(), &theme);
        let mark_tile = match &kin.mark {
            Some((tint, face)) => crate::mark::tile(agent_row::MARK, *tint, face.clone(), status, theme, ("pane-roster-mark", pane as usize)).into_any_element(),
            None => div()
                .w(px(agent_row::MARK))
                .flex_none()
                .flex()
                .items_center()
                .justify_center()
                .when(!word_shown, |this| this.child(widgets::dot(tone, 6.0)))
                .into_any_element(),
        };
        let buttons = div().flex().flex_none().items_center().children(door).child(open).children(stop).children(stop_room.then(|| div().w(px(agent_row::BUTTON)).flex_none())).into_any_element();
        let line = agent_row::draw(
            &row,
            words_room,
            theme,
            agent_row::Parts {
                mark: mark_tile,
                tail: None,
                actions: vec![buttons],
                names: agent_row::Names { word: Some(name("word")), age: None, says: Some(name("says")), place: None },
            },
        )
        .id(("pane-roster-line", pane as usize))
        .w_full()
        .when_some(hover, |line, (title, said)| match said {
            Some(said) => line.tooltip(widgets::tip_with(title, said, theme)),
            None => line.tooltip(widgets::tip_of(title, None, theme)),
        });
        let row_name = name("row");
        probe::named(div().w_full().px(px(design::SM)).flex().flex_col().child(line), move || row_name.clone()).into_any_element()
    }
}
