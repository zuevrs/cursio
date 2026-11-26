//! What a Thread holds of the panel of its side question, and the doors into it: `/btw question` in a Thread of omp opens it (or uses the one that is open) and asks the
//! question as a topic of its own; the card is drawn over the pane after the Thread's own rows and the card of a side, and goes with the Thread.

use super::card::{BtwCard, Closed};
use super::*;
use std::cell::Cell;
use std::rc::Rc;

/// What a Thread holds of its panel: the card when it is open, and the pane's size that the card's frames measure (kept here so that a card opened again does not wait
/// for a frame to learn it).
pub(in crate::chat_ui) struct Slot {
    open: Option<Open>,
    room: Rc<Cell<(f32, f32)>>,
}

impl Default for Slot {
    fn default() -> Self {
        Slot { open: None, room: Rc::new(Cell::new((0.0, 0.0))) }
    }
}

struct Open {
    card: Entity<BtwCard>,
    _closed: Subscription,
}

/// Whether `text`, the message as it was typed, is the command `/btw` and not `/side`, which share a row of the menu and the card of a side.
pub(in crate::chat_ui) fn typed_btw(text: &str) -> bool {
    text.trim_start().strip_prefix('/').and_then(|rest| rest.split_whitespace().next()).is_some_and(|name| name.eq_ignore_ascii_case("btw"))
}

impl ChatView {
    /// Whether this Thread has the side questions of omp: it is a Thread of omp, as the window's other screens of omp are asked for (`is_omp_thread`). An omp that was not
    /// started over its own protocol (it falls back to ACP where `--mode rpc` does not start) has no `btw`, and the engine says so when it is asked, in the sentence that the card
    /// shows in the place of the answer. Every other agent keeps the card of a side that is a fork.
    pub(in crate::chat_ui) fn btw_in_reach(&self, cx: &App) -> bool {
        self.is_omp_thread(cx)
    }

    /// `/btw question` in a Thread of omp: the panel opens, or the one that is open is used, and the question begins a topic of its own; with no question the panel only opens
    /// and has the keyboard. omp answers it from the session as it stands, and the answer is the panel's and never the Thread's. A card of a side that is open is put out of
    /// sight (its answer, if one is on its way, goes on), for the two stand in the same place. Where omp cannot be asked yet, the line that says so is the answer, for the Thread's
    /// own quiet line, and the words stay in the field.
    pub(crate) fn ask_btw(&mut self, question: &str, window: &mut Window, cx: &mut Context<Self>) -> Result<(), String> {
        if !self.terminal.read(cx).chat().is_some_and(|log| log.ready) {
            return Err(tr!("omp is not ready yet. Ask again in a moment.").to_string());
        }
        if self.btw.open.is_none() {
            self.hide_side(window, cx);
            let (theme, terminal, thread, room) = (self.theme, self.terminal.clone(), cx.entity().downgrade(), self.btw.room.clone());
            let card = cx.new(|cx| BtwCard::new(terminal, thread, theme, room, window, cx));
            // The keyboard was in the card (its field, or its close button), and the card goes: the Thread's own field takes it back, or the next Return and the window's
            // keys reach nothing until the person clicks.
            let closed = cx.subscribe_in(&card, window, |this, _, _: &Closed, window, cx| {
                this.end_btw(cx);
                window.focus(&this.focus, cx);
            });
            self.btw.open = Some(Open { card, _closed: closed });
        }
        if let Some(open) = &self.btw.open {
            open.card.update(cx, |card, cx| {
                if question.trim().is_empty() {
                    card.take_keyboard(window, cx);
                } else {
                    card.ask_new(question, window, cx);
                }
            });
        }
        cx.notify();
        Ok(())
    }

    /// The panel goes: an answer that is on its way is stopped, and nothing of it is left in this Thread (it never put a row in it).
    pub(crate) fn end_btw(&mut self, cx: &mut Context<Self>) {
        if let Some(open) = self.btw.open.take() {
            open.card.update(cx, |card, cx| card.end(cx));
            cx.notify();
        }
    }

    /// Whether the panel is open, for the tests of the window.
    #[cfg(all(test, feature = "offscreen"))]
    pub(crate) fn btw_is_open(&self) -> bool {
        self.btw.open.is_some()
    }

    /// The card, over the pane, when the panel is open.
    pub(in crate::chat_ui) fn btw_card(&self) -> Option<AnyElement> {
        self.btw.open.as_ref().map(|open| open.card.clone().into_any_element())
    }

    /// The Thread is given other colours: the card follows.
    pub(in crate::chat_ui) fn btw_retheme(&mut self, theme: Theme, cx: &mut Context<Self>) {
        if let Some(open) = &self.btw.open {
            open.card.update(cx, |card, cx| card.set_theme(theme, cx));
        }
    }

    /// Types into the field of the panel, when the keyboard is in it. Whether the words were taken.
    pub(crate) fn btw_type_text(&mut self, text: &str, window: &mut Window, cx: &mut Context<Self>) -> bool {
        let Some(card) = self.btw.open.as_ref().map(|open| open.card.clone()) else { return false };
        card.update(cx, |card, cx| card.type_text(text, window, cx))
    }

    /// The card, for the tests that type in its field and press its buttons.
    #[cfg(all(test, feature = "offscreen"))]
    pub(in crate::chat_ui) fn btw_card_entity(&self) -> Option<Entity<BtwCard>> {
        self.btw.open.as_ref().map(|open| open.card.clone())
    }
}
