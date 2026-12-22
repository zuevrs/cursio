//! The shell's side of a press on a card of the Board that answers what a Terminal agent asks on its screen
//! (`WorkspaceEvent::BoardAnswer`). It is the rail's own way: the answer is held for `[rail] undo` seconds, one at a time, by
//! `hold_answer`, and then typed by `send_held` through `answer_menu`, which reads the dialog again and refuses what has moved
//! (`send_answer` is the same function for the rail). What the Board's card adds is what it has no rail card for: the dialog is read once
//! more at the press, so that a dialog that moved since the card was drawn is refused there and nothing is held; the card says what became
//! of the press in its line (`Workspace::board_told`, on every way it can end, over ssh too); an agent that has said something since the
//! press is no longer asking what it was picked for, even with the same offers (`rail_said`); and the rail is left as the person had it
//! (`answered`): a press on the Board closes no card of the rail and moves no inbox, held or not, typed or refused.

use super::*;
use crate::layout::PaneId;

/// What came of an answer that was to be typed into an agent's dialog.
pub(super) enum Typed {
    /// Typed, and the dialog goes on (a box was ticked, the first of several questions): the card that shows it stays.
    Stays,
    /// Typed, and the question is over.
    Over,
    /// Nothing was typed, and the words that say why.
    Refused(String),
}

impl Shell {
    /// Types the answer `option` into the dialog of the agent `key` names, after the dialog was read again (`Workspace::answer_keys`: the
    /// offer at that place must still say `label`) and the queue took the answer (`take_ask`: one that was given a moment ago, or an ask
    /// that is gone, is not typed over). A step that leaves the dialog open (ticking a box, going on to the next page, opening the box for
    /// one's own words) is not the end of the ask: the ask stays in the queue until the choice that sends it.
    pub(super) fn answer_menu(&mut self, key: &rail::Key, option: usize, label: Option<&str>, cx: &mut Context<Self>) -> Typed {
        let typed = self.type_answer(key, option, label, cx);
        // The ask that the press was picked for is used up with it, whichever way it went (`take_ask` says the same of the queue): a press that was
        // refused, or that a Thread declined, leaves no pin behind to be taken for the answer of whatever the agent asks next.
        self.rail_asked = self.rail_asked.take().filter(|(asked, _)| asked != key);
        self.rail_said = self.rail_said.take().filter(|(said_for, _)| said_for != key);
        typed
    }

    /// What `answer_menu` does, before it lets go of the pins.
    fn type_answer(&mut self, key: &rail::Key, option: usize, label: Option<&str>, cx: &mut Context<Self>) -> Typed {
        // The choices of a Thread's question are answered by the Thread, by name: there is no dialog on a screen to read, nor keys to type.
        if let Some(typed) = self.answer_thread_offer(key, option, label, cx) {
            return typed;
        }
        let Some(workspace) = self.workspace_of(&key.0) else {
            return Typed::Refused(tr!("Not sent: that computer is not open").to_string());
        };
        // A press of a card of the Board was picked for the agent as it stood: one that has said something since has asked another question or has been
        // answered where it stands, and the dialog it shows, with the very offers that were drawn, is not what the press was for.
        if let Some((_, said)) = self.rail_said.as_ref().filter(|(said_for, _)| said_for == key)
            && let Err(unsent) = workspace.read(cx).unchanged_since(key.1, *said, cx)
        {
            return Typed::Refused(unsent.words().to_string());
        }
        let answer = match workspace.read(cx).answer_keys(key.1, option, label, cx) {
            Ok(answer) => answer,
            Err(unsent) => return Typed::Refused(unsent.words().to_string()),
        };
        if !answer.stays_open && !self.take_ask(key, option, cx) {
            let words = self.asks_refused.as_ref().map_or_else(|| tr!("Not sent").to_string(), |refused| refused.words());
            return Typed::Refused(words);
        }
        let stays_open = answer.stays_open;
        // A step that leaves the dialog open does not settle the pane: it still asks, and what flags it stays (`press_in_going_on`).
        workspace.update(cx, |workspace, cx| {
            if stays_open {
                workspace.press_in_going_on(key.1, answer.keys, cx)
            } else {
                workspace.press_in(key.1, answer.keys, cx)
            }
        });
        if stays_open { Typed::Stays } else { Typed::Over }
    }

    /// Says on the card of the Board what became of an answer for the agent `key` names: why it was not typed, or (when it was typed, or
    /// taken back) that the note of its being held is done with. A Board that is not open has no card, and says nothing.
    pub(super) fn told_the_board(&self, key: &rail::Key, typed: &Typed, cx: &mut Context<Self>) {
        let Some(workspace) = self.workspace_of(&key.0) else {
            return;
        };
        let words = match typed {
            Typed::Refused(words) => Some(words.clone()),
            Typed::Stays | Typed::Over => None,
        };
        workspace.update(cx, |workspace, cx| workspace.board_told(key.1, words, cx));
    }

    /// What an answer that was picked leaves of the rail once it has been typed or refused: a card of the Board that pressed it is told (`told_the_board`),
    /// and a question that goes on keeps its card, which shows what comes next. An answer that the rail's card gave puts the card of that agent away, and the
    /// inbox goes on from it; a person who has gone to the card of another agent meanwhile keeps that card. An answer that a card of the Board gave touches
    /// neither, on whichever way it ended and whether or not it was held: the person is on the Board, and what they have open on the rail, or began to
    /// write there, is where they left it.
    pub(super) fn answered(&mut self, key: &rail::Key, typed: &Typed, from_board: bool, cx: &mut Context<Self>) {
        self.told_the_board(key, typed, cx);
        if from_board || matches!(typed, Typed::Stays) {
            return;
        }
        if self.rail_card.as_ref() == Some(key) {
            self.rail_card = None;
            self.move_on(key, cx);
        }
    }

    /// Lets go of the answer that is held, and of what it was picked for: nothing is sent, and a card of the Board that said it was sending it says so no
    /// more. It is all that a later press on a card of the Board does to the one before it. Taking an answer back from the rail's card (`take_back`)
    /// also lets go of what is kept for the agent whose card is open, which is no business of a press on the Board.
    pub(super) fn drop_held(&mut self, cx: &mut Context<Self>) {
        if let Some(held) = self.rail_pending.take() {
            self.told_the_board(&held.key, &Typed::Over, cx);
        }
        self.rail_pending_task = None;
        self.rail_asked = None;
        self.rail_asked_as = None;
        self.rail_from_board = None;
        self.rail_said = None;
        self.rail_asked_words = None;
    }

    /// What the agent of `key` last said of itself (`Workspace::pane_status_serial`): none for a pane that says nothing, and for a computer that is not open and says nothing of it.
    pub(super) fn status_serial_of(&self, key: &rail::Key, cx: &App) -> Option<u64> {
        // A computer that is not open has no window to say it: what it said of the agent when it was last asked is what the card was drawn from (`farwatch::Row::said`).
        if self.is_far(key, cx) {
            let watch = self.far.watches.iter().find(|watch| key.0.as_deref() == Some(watch.name.as_str()))?;
            return watch.rows.iter().find(|row| row.pane == key.1)?.said;
        }
        self.workspace_of(&key.0)?.read(cx).pane_status_serial(key.1, cx)
    }

    /// A card of the Board pressed an offer of what a Terminal agent asks on its screen: the offer's place in the dialog and the words it
    /// was drawn with. It is what a press on the rail's card is (`hold_answer`: the same hold of `[rail] undo` seconds, one at a time, the
    /// same refusal of a dialog that moved), with the card saying `Sending ...` while it is held. The rail reads the offer from its open
    /// card; the Board has none, so the dialog is read now, and a press on a dialog that already moved is refused here with nothing held.
    pub(super) fn answer_from_board(
        &mut self,
        source: &Entity<Workspace>,
        pane: PaneId,
        option: usize,
        label: &str,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(at) = self.position_of(source) else {
            return;
        };
        let key: rail::Key = (if at == 0 { None } else { Some(self.list[at].name.clone()) }, pane);
        if let Err(unsent) = source.read(cx).answer_keys(pane, option, Some(label), cx) {
            source.update(cx, |workspace, cx| workspace.board_told(pane, Some(unsent.words().to_string()), cx));
            return;
        }
        // A card keeps its buttons while an answer for its agent is held: a press on another of them within the hold is the person changing
        // their mind, so the later press replaces the earlier, which is let go of and never typed (the rail's own pills are gone while
        // one is held, so it has no such case). Only that answer is let go of: what the rail's card holds for the agent whose card is open
        // is not the business of a press on the Board.
        if self.rail_pending.as_ref().is_some_and(|held| held.key == key && held.is_held()) {
            self.drop_held(cx);
        }
        let title = self
            .rail_entries(cx)
            .iter()
            .find(|agent| agent.key == key)
            .map_or_else(|| tr!("the agent").to_string(), |agent| agent.title().to_string());
        self.hold_answer(&key, option, label.to_string(), title, true, window, cx);
        // While it is held, the card says what is about to be sent, in the rail's words for it.
        if let Some(held) = self.rail_pending.as_ref().filter(|held| held.key == key && held.is_held()) {
            let words = held.words(true);
            source.update(cx, |workspace, cx| workspace.board_told(pane, Some(words), cx));
        }
        self.refresh_rail(window, cx);
    }
}

/// What the tests of a press on the Board read of the rail, and put on it: the card that is open (`workspace::overview::trays::board_return_tests`).
#[cfg(all(test, feature = "offscreen"))]
impl Shell {
    pub(crate) fn open_card_for_test(&self) -> Option<rail::Key> {
        self.rail_card.clone()
    }

    /// The card of the agent at `key` is opened, as a press on its tile does it, and the rail is put in order with what it shows.
    pub(crate) fn show_card_for_test(&mut self, key: rail::Key, window: &Window, cx: &mut Context<Self>) {
        self.rail_card = Some(key);
        self.refresh_rail(window, cx);
    }

    /// A press on the choice at `at` of the open card of the agent at `key`, as the card's row says it to the shell.
    pub(crate) fn rail_answer_for_test(&mut self, key: rail::Key, at: usize, window: &mut Window, cx: &mut Context<Self>) {
        let state = self.rail.state.clone();
        self.on_rail(&state, &crate::rail_ui::RailEvent::Answer(key, at), window, cx);
    }

    /// The words `text` are sent from the card of the agent at `key`, as its field says them to the shell.
    pub(crate) fn rail_reply_for_test(&mut self, key: rail::Key, text: &str, window: &mut Window, cx: &mut Context<Self>) {
        let state = self.rail.state.clone();
        self.on_rail(&state, &crate::rail_ui::RailEvent::Reply(key, text.to_string()), window, cx);
    }
}
