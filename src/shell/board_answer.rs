//! The shell's side of a press on a card of the Board that answers what a Terminal agent asks on its screen
//! (`WorkspaceEvent::BoardAnswer`). It is the rail's own way and nothing beside it: the answer is held for `[rail] undo` seconds, one
//! at a time, by `hold_answer`, and then typed by `send_held` through `answer_menu`, which reads the dialog again and refuses what has
//! moved (`send_answer` is the same function for the rail). What the Board's card adds is only what it has no rail card for: the dialog
//! is read once more at the press, so that a dialog that moved since the card was drawn is refused there and nothing is held, and the
//! card says what became of the press in its line (`Workspace::board_told`).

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
        typed
    }

    /// What `answer_menu` does, before it lets go of the pin.
    fn type_answer(&mut self, key: &rail::Key, option: usize, label: Option<&str>, cx: &mut Context<Self>) -> Typed {
        // The choices of a Thread's question are answered by the Thread, by name: there is no dialog on a screen to read, nor keys to type.
        if let Some(typed) = self.answer_thread_offer(key, option, label, cx) {
            return typed;
        }
        let Some(workspace) = self.workspace_of(&key.0) else {
            return Typed::Refused(tr!("Not sent: that computer is not open").to_string());
        };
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
        // their mind, so the later press replaces the earlier, which is taken back and never typed (the rail's own pills are gone while
        // one is held, so it has no such case).
        if self.rail_pending.as_ref().is_some_and(|held| held.key == key && held.is_held()) {
            self.take_back(cx);
        }
        let title = self
            .rail_entries(cx)
            .iter()
            .find(|agent| agent.key == key)
            .map_or_else(|| tr!("the agent").to_string(), |agent| agent.title().to_string());
        self.hold_answer(&key, option, label.to_string(), title, window, cx);
        // While it is held, the card says what is about to be sent, in the rail's words for it.
        if let Some(held) = self.rail_pending.as_ref().filter(|held| held.key == key && held.is_held()) {
            let words = held.words(true);
            source.update(cx, |workspace, cx| workspace.board_told(pane, Some(words), cx));
        }
        self.refresh_rail(window, cx);
    }
}
