//! The report of the context: a sheet over the Thread that says what this Thread's context holds, from the tray's `View report` or from a part of its legend.
//!
//! It is made of what the Thread already holds and asks nothing of an agent by itself: the snapshot of the parts that an agent gave when it was asked (`chat::parts`, asked by `/context` and
//! only by a press: `Get breakdown`, `Update` or `Refresh`), the totals that every agent gives, and an estimate of what the rows on screen weigh (`chat::parts::local`), which is Cursio's own and
//! is said to be (never added to the agent's count). Nothing is read from the disk, no text leaves the Thread, and opening or closing the sheet sends nothing and compacts nothing: the Thread under
//! it keeps its place, its field and its selection, and gets the keyboard back where it had it (as `table_big` does).
//!
//! `model.rs` makes what is said from the Thread's values (read by tests with no window), `donut.rs` is the ring chart, `draw.rs` lays it all out, and this file keeps the sheet's own state (which parts
//! are open, which is pointed at, how many turns are drawn) and puts the sheet up and away.

use super::cursor::Buttons;
use super::*;
use crate::chat::parts::local::Estimate;
use gpui_kit::{Bounds, Pixels, ScrollHandle};
use std::cell::Cell;
use std::rc::Rc;

mod donut;
mod draw;
pub(super) mod model;

/// The id the sheet is drawn under, and the name a script finds it by.
pub(super) const LAYER: &str = "chat-report";

/// What the Thread had when the estimate of its rows was made, so that it is made again only when that changes: how many rows there were, whether a turn was at work, and, once none is, how
/// much news the agent had told. A turn that is streaming grows its last row without changing the first two, so the estimate is not remade at every frame of a long answer.
type Key = (usize, bool, u64);

struct Cache {
    key: Key,
    turns: Rc<model::Turns>,
}

/// The sheet that is up over the Thread.
pub(super) struct ContextReport {
    focus: FocusHandle,
    /// Where the sheet's body is scrolled, so that a part that is pressed in the tray is brought into view.
    scroll: ScrollHandle,
    /// The parts and turns that are open (a part by its id, a turn by `turn-N`).
    open: HashSet<String>,
    /// The part that the pointer or the keyboard is on, which the ring and the list both light.
    pointed: Option<String>,
    /// How many turns are drawn: the first `model::FIRST_TURNS`, and more each time that `Show more` is pressed.
    turns_shown: usize,
    /// Where the ring was drawn last, for the pointer to find the piece it is on.
    donut: Rc<Cell<Bounds<Pixels>>>,
    /// The stops of the Tab key of the sheet, by name: each is made once, so that the keyboard stays where it is while the sheet is drawn again.
    stops: RefCell<HashMap<String, FocusHandle>>,
    cache: RefCell<Option<Cache>>,
    /// A part that is to be brought into view when the sheet has laid it out: set when the sheet opens at a part, taken by the frame that scrolls to it.
    reveal: RefCell<Option<String>>,
}

impl ContextReport {
    /// The stop of the Tab key called `name`.
    pub(self) fn stop(&self, name: &str, cx: &App) -> FocusHandle {
        self.stops.borrow_mut().entry(name.to_string()).or_insert_with(|| cx.focus_handle().tab_stop(true)).clone()
    }

    /// What the rows of the Thread weigh by the estimate, made again only when the Thread has changed in a way that moves it (`Key`).
    fn turns(&self, log: &chat::ChatLog) -> Rc<model::Turns> {
        let key: Key = (log.items.len(), log.working.is_some(), if log.working.is_some() { 0 } else { log.news });
        if let Some(cache) = self.cache.borrow().as_ref().filter(|cache| cache.key == key) {
            return cache.turns.clone();
        }
        let turns = Rc::new(model::turns_of(&Estimate::of(&log.items)));
        *self.cache.borrow_mut() = Some(Cache { key, turns: turns.clone() });
        turns
    }
}

impl ChatView {
    /// Puts the report over the Thread, with the part `part` open and in view where one is named. The keyboard goes to the sheet. Nothing is sent to the agent and nothing is compacted.
    pub(super) fn open_context_report(&mut self, part: Option<String>, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(thread) = self.thread_beside()
            && thread.update(cx, |thread, cx| thread.open_context_report(part.clone(), window, cx)).is_ok()
        {
            return;
        }
        let focus = cx.focus_handle();
        let mut open = HashSet::new();
        // A Thread whose agent said no parts has one thing to look at: what its own rows weigh.
        let parts = self.terminal.read(cx).chat().and_then(|log| log.context_parts()).is_some();
        if !parts {
            open.insert(model::THREAD.to_string());
        }
        let scroll = ScrollHandle::new();
        if let Some(part) = &part {
            open.insert(part.clone());
        }
        let reveal = RefCell::new(part.clone());
        self.report = Some(ContextReport {
            focus: focus.clone(),
            scroll,
            open,
            pointed: part,
            turns_shown: model::FIRST_TURNS,
            donut: Rc::new(Cell::new(Bounds::default())),
            stops: RefCell::new(HashMap::new()),
            cache: RefCell::new(None),
            reveal,
        });
        // The keyboard goes to the sheet when the press that opened it is over: the control that was pressed has taken it for itself as the press began.
        cx.defer_in(window, move |_, window, cx| window.focus(&focus, cx));
        cx.notify();
    }

    /// Puts the report away, and says whether there was one: Escape that closed it is taken, and goes no further. The keyboard goes back to where the sheet had it from, the field.
    pub(super) fn close_context_report(&mut self, window: &mut Window, cx: &mut Context<Self>) -> bool {
        let Some(report) = self.report.take() else { return false };
        let inside = report.focus.contains_focused(window, cx) || report.stops.borrow().values().any(|stop| stop.contains_focused(window, cx));
        if inside {
            window.focus(&self.focus, cx);
        }
        cx.notify();
        true
    }

    /// The part that the pointer or the keyboard is on, or none: what lights the piece of the ring and the row of the list together.
    pub(super) fn report_point(&mut self, part: Option<String>, cx: &mut Context<Self>) {
        let Some(report) = self.report.as_mut() else { return };
        if report.pointed != part {
            report.pointed = part;
            cx.notify();
        }
    }

    /// The pointer left the part `id`, or the keyboard did: nothing is lit then, unless the pointer has gone on to another part by now (its `report_point` came first).
    pub(super) fn report_leave(&mut self, id: &str, cx: &mut Context<Self>) {
        let Some(report) = self.report.as_mut() else { return };
        if report.pointed.as_deref() == Some(id) {
            report.pointed = None;
            cx.notify();
        }
    }

    /// Opens the part `id` and brings it into view: what pressing the ring's piece or the line that points at the largest part does.
    pub(super) fn report_open_part(&mut self, id: String, cx: &mut Context<Self>) {
        let Some(report) = self.report.as_mut() else { return };
        report.open.insert(id.clone());
        report.pointed = Some(id.clone());
        *report.reveal.borrow_mut() = Some(id);
        cx.notify();
    }

    /// Opens a part or a turn that is closed, and closes one that is open.
    pub(super) fn report_toggle(&mut self, id: String, cx: &mut Context<Self>) {
        let Some(report) = self.report.as_mut() else { return };
        if !report.open.remove(&id) {
            report.open.insert(id);
        }
        cx.notify();
    }

    /// Opens all of `ids` or closes all of them (and the turns with them).
    pub(super) fn report_set_all(&mut self, ids: Vec<String>, open: bool, cx: &mut Context<Self>) {
        let Some(report) = self.report.as_mut() else { return };
        if open {
            report.open.extend(ids);
        } else {
            report.open.clear();
        }
        cx.notify();
    }

    /// Draws more turns of the Thread.
    pub(super) fn report_more_turns(&mut self, cx: &mut Context<Self>) {
        let Some(report) = self.report.as_mut() else { return };
        report.turns_shown = report.turns_shown.saturating_add(model::MORE_TURNS);
        cx.notify();
    }

    /// The part after (`step` 1) or before (`step` -1) the one that is pointed at, for the arrow keys on the ring: the list wraps at neither end.
    pub(super) fn report_step(&mut self, ids: &[String], step: isize, cx: &mut Context<Self>) {
        let Some(report) = self.report.as_mut() else { return };
        let at = report.pointed.as_ref().and_then(|now| ids.iter().position(|id| id == now));
        let next = match (at, step.signum()) {
            (None, 1) => 0,
            (None, _) => ids.len().saturating_sub(1),
            (Some(at), step) => at.saturating_add_signed(step).min(ids.len().saturating_sub(1)),
        };
        if let Some(id) = ids.get(next) {
            report.pointed = Some(id.clone());
            cx.notify();
        }
    }

    /// The sheet over the Thread while the report is open: a scrim that holds the pointer and puts the sheet away when it is pressed, and a card with the way back, the ring, the figures and the parts.
    pub(super) fn context_report_layer(&self, window: &mut Window, cx: &mut Context<Self>) -> Option<AnyElement> {
        let report = self.report.as_ref()?;
        let theme = self.theme;
        let terminal = self.terminal.read(cx);
        let log = terminal.chat();
        let held = log.and_then(|log| log.context_parts()).cloned();
        let usage = log.and_then(|log| log.usage.clone());
        let who = log.map(|log| log.who.clone()).unwrap_or_default();
        let turns = log.map(|log| report.turns(log));
        let point = log.and_then(|log| log.compacts_at());
        let Buttons { parts: door, look, .. } = self.tray_buttons(cx);
        let said = model::report_of(held.as_ref(), usage.as_ref(), &who, door, look);
        let card = draw::sheet(&draw::Frame { said: &said, turns: turns.as_deref(), who: &who, door, look, point, theme, state: report, view: cx.entity().downgrade(), cx }, window);
        Some(
            named(
                div()
                    .id(LAYER)
                    .absolute()
                    .top_0()
                    .left_0()
                    .size_full()
                    .occlude()
                    .p(px(S5))
                    .flex()
                    .justify_center()
                    .bg(theme.scrim)
                    .on_mouse_down(
                        gpui_kit::MouseButton::Left,
                        cx.listener(|this, _: &gpui_kit::MouseDownEvent, window, cx| {
                            this.close_context_report(window, cx);
                        }),
                    )
                    .child(card),
                || LAYER.to_string(),
            )
            .into_any_element(),
        )
    }
}
