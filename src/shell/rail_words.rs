//! The words that are typed on a card of the rail and sent (`RailEvent::Reply`). What they are is decided once (`rail::words::typed_for`, from what the card shows and what the queue of
//! asks holds), and a refused or failed send gives the person their words back in the card's field with the reason: the card has emptied its field as it sent, and a line that was
//! not taken must not cost what was written.

use super::*;
use crate::rail::words::{Typed, typed_for};
use crate::workspace::notify_actions::Declined;

impl Shell {
    /// What typed words are on the card of `key` now: read from the card's own menu and the queue's ask for the pane, as the card read them to offer its field.
    pub(super) fn typed_on_card(&self, key: &rail::Key, cx: &App) -> Typed {
        let menu = self.rail.state.read(cx).card.as_ref().filter(|card| &card.agent.key == key).and_then(|card| card.menu.clone());
        typed_for(menu.as_ref(), self.asks.of_pane(key))
    }

    /// The question of a Thread that the queue holds for the pane at `key`: the one the card is showing, and so the one that words typed on it are the answer to.
    fn asked_of(&self, key: &rail::Key) -> Option<u64> {
        match self.asks.of_pane(key)?.route {
            crate::waiting::Route::Acp { ask, .. } => Some(ask),
            _ => None,
        }
    }

    /// Whether the card of `key` still shows the ask that the queue holds for its pane. The queue is put in order on its own as well (an answer from a banner, the quick entry opening) and the open
    /// card is drawn again a moment after (`keep_card_current`): words that are sent in that moment were written beside the question that the card showed, and not the one that has come since,
    /// and they would be the answer to a question that was not read. A reply that comes from no card of this agent (a script) has nothing that was shown to be held against.
    fn card_shows_the_ask(&self, key: &rail::Key, cx: &App) -> bool {
        let shown = self.rail.state.read(cx).card.as_ref().filter(|card| &card.agent.key == key).map(|card| card.stack.ask.clone());
        shown.is_none_or(|shown| shown == self.asks.of_pane(key).map(|waiting| waiting.id.clone()))
    }

    /// Whether the words written on the card of `key` are for another ask than the queue holds for the pane now (`card_shows_the_ask`): then nothing is sent, and the person has them back with
    /// the reason (the ask changed, or is gone). It is the same for the agents of this computer and of the others, for words that answered a question are not to be typed as a message once the
    /// question was answered, nor in answer to the next.
    pub(super) fn words_are_for_another_ask(&mut self, key: &rail::Key, text: &str, window: &mut Window, cx: &mut Context<Self>) -> bool {
        if self.card_shows_the_ask(key, cx) {
            return false;
        }
        let why = if self.asks.of_pane(key).is_some() { Declined::Changed } else { Declined::Gone };
        self.give_words_back(key, text, why.words().to_string(), window, cx);
        true
    }

    /// The words typed on the card of the agent at `key` on this computer are sent. They go once, as what they are for the agent (a message, or the answer it asks in words); where they are
    /// words at a choice, where the Thread or the program does not take them, or where the ask was answered or replaced a moment ago, nothing is sent and the person has them back with the reason.
    pub(super) fn rail_reply(&mut self, key: &rail::Key, text: &str, window: &mut Window, cx: &mut Context<Self>) {
        let Some(workspace) = self.workspace_of(&key.0) else {
            self.give_words_back(key, text, tr!("That agent is not there any more").to_string(), window, cx);
            return;
        };
        // The card is drawn again with what is asked now when the words come back, and the next press is for that.
        if self.words_are_for_another_ask(key, text, window, cx) {
            return;
        }
        let typed = self.typed_on_card(key, cx);
        let asked = self.asked_of(key);
        match workspace.update(cx, |workspace, cx| workspace.say_card_words(key.1, text, typed, asked, cx)) {
            Ok(()) => {
                // The words are away: what they answered is answered once for every place, and a second answer to it is refused.
                let _ = self.take_reply(key, text, cx);
                // Said and done with: the user goes back to what they were doing, or on to the next that asks, from the inbox.
                self.rail_card = None;
                self.move_on(key, cx);
            }
            Err(why) => self.give_words_back(key, text, why, window, cx),
        }
    }

    /// The words are not sent: the reason is said on the rail, and the words are in the field of the card again (`CardView::put_back`).
    pub(super) fn give_words_back(&mut self, key: &rail::Key, text: &str, why: String, window: &mut Window, cx: &mut Context<Self>) {
        self.voice.notice(why, Instant::now());
        self.refresh_rail(window, cx);
        self.words_back(key, text, window, cx);
    }

    /// Words that were sent from the card of the agent at `key` and did not get there, where the card or the rail has said why itself, are the agent's reply again: in the field of its card when that
    /// card is open and shows one, and else kept for the agent, so that its field has them when its card is open. It is done once the event that sent them is over, as the card is in the
    /// middle of it, and after `refresh_rail`, which has the card turn its field away to the note and forget what it held; with no card open they are kept for the agent all the same.
    pub(super) fn words_back(&mut self, key: &rail::Key, text: &str, window: &Window, cx: &mut Context<Self>) {
        let (key, text) = (key.clone(), text.to_string());
        cx.defer_in(window, move |this, _, cx| {
            if let (Some(handle), Some(view)) = (this.rail.card_handle(), this.rail.card_view()) {
                let _ = handle.update(cx, |_, window, cx| view.update(cx, |card, cx| card.put_back(&key, &text, window, cx)));
            } else if let Some(agent) = this.rail.state.read(cx).agents.iter().find(|agent| agent.key == key).cloned() {
                crate::rail_ui::replies::give_back(&agent, &text);
            }
        });
    }
}
