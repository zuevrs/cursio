//! What a Thread holds of the panel of its side question, and the doors into it: `Ask on the side` in a Thread of omp (the key, the palette, the pane's menu, `/btw` and `/side`,
//! `Move to side`: `side::Way::Own`) opens it (or uses the one that is open) and asks the question as a topic of its own; the card is drawn over the pane after the Thread's own rows
//! and the card of a side, and goes with the Thread.

use super::card::{BtwCard, Closed};
use super::side::Kept;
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
    /// The hand moved or sized the card: the window is told, to write it down.
    _kept: Subscription,
}

impl ChatView {
    /// `Ask on the side` in a Thread of omp over its own protocol (`side::Way::Own`): the panel opens, or the one that is open is used, and the question begins a topic of its
    /// own; with no question the panel only opens and has the keyboard. omp answers it from the session as it stands, with the reply that is being written in it, and the answer is
    /// the panel's and never the Thread's. A card of a side that is open is put out of sight (its answer, if one is on its way, goes on), for the two stand in the same place.
    /// Where omp cannot be asked yet, the line that says so is the answer, for the Thread's own quiet line, and the words stay in the field. So they do where the link is down and the card holds words
    /// that the person typed in its own field: the question cannot go back under them (`BtwCard::ask_new`).
    pub(crate) fn ask_btw(&mut self, question: &str, window: &mut Window, cx: &mut Context<Self>) -> Result<(), String> {
        if !self.terminal.read(cx).chat().is_some_and(|log| log.ready) {
            return Err(tr!("omp is not ready yet. Ask again in a moment.").to_string());
        }
        if self.btw.open.is_none() {
            self.hide_side(window, cx);
            let (theme, terminal, thread, room, memory) = (self.theme, self.terminal.clone(), cx.entity().downgrade(), self.btw.room.clone(), self.side_memory());
            let card = cx.new(|cx| BtwCard::new(terminal, thread, theme, room, memory, window, cx));
            // The keyboard was in the card (its field, or its close button), and the card goes: the Thread's own field takes it back, or the next Return and the window's
            // keys reach nothing until the person clicks.
            let closed = cx.subscribe_in(&card, window, |this, _, _: &Closed, window, cx| {
                this.end_btw(cx);
                window.focus(&this.focus, cx);
            });
            // The person's hand moved or sized the card: the window is told, and it writes down what is in the shared memory.
            let kept = cx.subscribe(&card, |_, _, _: &Kept, cx| cx.emit(ChatEvent::SideCard));
            self.btw.open = Some(Open { card, _closed: closed, _kept: kept });
        }
        if let Some(open) = &self.btw.open {
            let taken = open.card.update(cx, |card, cx| {
                if question.trim().is_empty() {
                    card.take_keyboard(window, cx);
                    true
                } else {
                    card.ask_new(question, window, cx)
                }
            });
            // The question could not go (the link is down) and words of the person's own stand in the field of the card: it is not let go of. It is the Thread's own field that keeps it, as where omp
            // cannot be asked yet, and the reason is the line that the card says under its list.
            if !taken {
                let why = open.card.read(cx).said_under().unwrap_or_else(|| tr!("omp is not ready yet. Ask again in a moment.").to_string());
                cx.notify();
                return Err(why);
            }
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

    /// Whether the panel is open.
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
