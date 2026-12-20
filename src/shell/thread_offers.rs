//! The choices of a question that a Thread asks, on the card of the rail: what the card draws of them, and what a press on one of them does.
//!
//! A Thread has no screen to read a menu off and no keys to type into one, so its choices are told by the Thread (`ChatView::rail_offers`) and a press on
//! one is the Thread's own answer (`ChatView::answer_from_rail`). What a press says to the Thread is the number of its ask, the place of the row and the
//! words the row was drawn with, and it is given only to a question that still shows exactly the card that was pressed: an answer is never guessed at.

use super::board_answer::Typed;
use super::*;
use crate::menu::{Kind as MenuKind, Menu};
use crate::waiting::{Kind as AskKind, Route};
use crate::workspace::notify_actions::Declined;

impl Shell {
    /// The Thread's number for the question that the pane of `key` asks now, and the menu that its card draws, when the question has choices to press
    /// (`ChatView::rail_offers`). None for every other ask (a permission, a plan, a sign-in, a set of questions, a secret): those keep their own flow.
    /// The queue says what is asked and by which road, and the Thread says what its card offers: neither is read off a screen.
    fn thread_offers_of(&self, key: &rail::Key, cx: &App) -> Option<(u64, Menu)> {
        let waiting = self.asks.of_pane(key)?;
        let Route::Acp { pane, ask } = &waiting.route else {
            return None;
        };
        if pane != key || waiting.kind != AskKind::Question {
            return None;
        }
        let offers = self.workspace_of(&key.0)?.read(cx).rail_offers(key.1, *ask, cx)?;
        let kind = if offers.words { MenuKind::OfferedOrWords } else { MenuKind::Offered };
        Some((*ask, Menu { kind, question: Some(offers.question), options: offers.rows, cursor: None, more: false }))
    }

    /// What the card of the rail draws as the menu of a Thread's question (`rail_card_of`).
    pub(super) fn thread_offers_menu(&self, key: &rail::Key, cx: &App) -> Option<Menu> {
        self.thread_offers_of(key, cx).map(|(_, menu)| menu)
    }

    /// The menu that the open card of this agent shows now, when it is one that a Thread told: what a press is made on.
    pub(super) fn drawn_offers(&self, key: &rail::Key, cx: &App) -> Option<Menu> {
        let state = self.rail.state.read(cx);
        let card = state.card.as_ref().filter(|card| &card.agent.key == key)?;
        card.menu.clone().filter(|menu| matches!(menu.kind, MenuKind::Offered | MenuKind::OfferedOrWords))
    }

    /// The ask that the open card of this agent was drawn for, in the queue's name for it (`rail::Stack::ask`): the one that a person who presses on the card has seen. None where the open card is
    /// another agent's, or was drawn before the queue came to hold an ask of this one.
    pub(super) fn drawn_ask_of(&self, key: &rail::Key, cx: &App) -> Option<crate::waiting::Id> {
        let state = self.rail.state.read(cx);
        state.card.as_ref().filter(|card| &card.agent.key == key).and_then(|card| card.stack.ask.clone())
    }

    /// A press on a choice, as `answer_menu` is asked it: Some(what came of it) for a question that a Thread asks, or that the press was made on a card of
    /// a Thread's question for; None for every other, which is typed as it always was. The card that was pressed (`rail_asked_as`) must be what the Thread
    /// asks now, word for word, and the row must say what it said then. Nothing is told to the agent for a press that does not find them: the card stays as
    /// it stands (`Typed::Stays`) and the rail says why. The queue takes the answer after the Thread has it, so that a press that the Thread declines
    /// does not use the ask up, and a second press finds the ask gone.
    pub(super) fn answer_thread_offer(&mut self, key: &rail::Key, option: usize, label: Option<&str>, cx: &mut Context<Self>) -> Option<Typed> {
        let drawn = self.rail_asked_as.take().filter(|(asked, _)| asked == key).map(|(_, menu)| menu);
        let live = self.thread_offers_of(key, cx);
        let (number, menu) = match (&drawn, live) {
            (None, None) => return None,
            (Some(drawn), Some((number, menu))) if *drawn == menu => (number, menu),
            (_, live) => {
                let why = if live.is_some() { Declined::Changed } else { Declined::Gone };
                return Some(self.declined_offer(why));
            }
        };
        let Some(label) = label.filter(|label| menu.options.get(option).is_some_and(|offered| offered.as_str() == *label)) else {
            return Some(self.declined_offer(Declined::Changed));
        };
        // The ask that the press was picked for is the one that is asked: the queue takes this answer and no other's, though the Thread asks the same words with the same choices again.
        let pinned = self.rail_asked.as_ref().filter(|(asked, _)| asked == key).map(|(_, id)| id.clone());
        let asked = self.ask_of(key);
        if pinned.is_some_and(|id| asked.as_ref() != Some(&id)) {
            return Some(self.declined_offer(if asked.is_some() { Declined::Changed } else { Declined::Gone }));
        }
        let Some(workspace) = self.workspace_of(&key.0) else {
            return Some(self.declined_offer(Declined::Gone));
        };
        let told = workspace.update(cx, |workspace, cx| workspace.answer_from_rail(key.1, number, option, label, cx));
        match told {
            Ok(offer) => {
                // It is on its way to the agent whatever the queue says next; the queue found this ask a moment ago (above).
                self.take_ask(key, offer, cx);
                Some(Typed::Over)
            }
            Err(why) => Some(self.declined_offer(why)),
        }
    }

    /// A press that was declined: nothing is told to the agent, the card stays and the rail says why, in the line it keeps for what could not be sent.
    fn declined_offer(&mut self, why: Declined) -> Typed {
        self.voice.notice(why.words().to_string(), Instant::now());
        Typed::Stays
    }
}
