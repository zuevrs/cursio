//! The reply that a card of the rail hands over with its `Open in Thread` is on its way into the Thread of the pane (`chat_ui::card_reply` takes it into the field): the window finds the
//! Thread of the pane and gives it the words, once. Where the pane has no Thread to take them (a Terminal, a pane that was closed, one that is being signed in) nothing is changed, the reply
//! stays in the card, and the window says so quietly: the person saw the card go and would not know where the words went.

use super::*;
use crate::chat_ui::card_reply::Taken;
use crate::rail::hand_over::transfer::Handoff;

impl Workspace {
    /// Keep a typed answer on its question. A pane that cannot take it leaves the card open.
    pub(crate) fn keep_card_answer(&mut self, id: PaneId, ask: u64, words: &str, window: &mut Window, cx: &mut Context<Self>) -> bool {
        let Some(chat) = self.panes.get(&id).filter(|pane| pane.shows_chat()).and_then(|pane| pane.chat.clone()) else { return false };
        chat.update(cx, |chat, cx| chat.keep_card_answer(ask, words, window, cx))
    }

    /// The words of the reply (`said`) of `handoff` go to the Thread of pane `id`, which is in front. What came of it is `Taken`; where it is `No` the handoff is over and the reply is in the
    /// card as it was.
    pub fn carry_card_reply(&mut self, id: PaneId, handoff: Handoff, said: &str, window: &mut Window, cx: &mut Context<Self>) -> Taken {
        let chat = self.panes.get(&id).filter(|pane| pane.shows_chat()).and_then(|pane| pane.chat.clone());
        let taken = match chat {
            Some(chat) => chat.update(cx, |chat, cx| chat.take_card_reply(handoff, said, window, cx)),
            None => {
                crate::rail_ui::offered::fail(&handoff);
                Taken::No
            }
        };
        if taken == Taken::No {
            self.say_plain_here(tr!("The reply is still in the card").to_string(), cx);
        }
        taken
    }
}

/// What the trace of a reply in the rail needs of a window, which only a test of the window can reach (`shell/rail_reply_trip_tests.rs`).
#[cfg(all(test, feature = "offscreen"))]
impl Workspace {
    /// A stand-in pane `id` in a tab called `tab` (the name that the rail gives as where the agent is), whose program has told what an agent tells: two Threads of one program are two
    /// places on the rail when their tabs are named apart.
    pub(crate) fn thread_in_tab_for_test(&mut self, id: PaneId, tab: &str, events: &[crate::chat::Event], window: &mut Window, cx: &mut Context<Self>) {
        super::door_tests::tab_of(self, &[id], tab, window, cx);
        let terminal = self.panes[&id].terminal.clone();
        terminal.update(cx, |terminal, cx| {
            terminal.hears(events, cx);
            cx.notify();
        });
    }

    /// What is written in the field of the Thread of pane `id`, none where the pane has no Thread.
    pub(crate) fn thread_draft_for_test(&self, id: PaneId, cx: &gpui_kit::App) -> Option<String> {
        self.panes.get(&id)?.chat.as_ref().map(|chat| chat.read(cx).draft(cx))
    }

    /// The pane `child` was begun by the pane `parent`, as the server tells the window at every look at its panes: the rail stands the one under the other.
    pub(crate) fn began_by_for_test(&self, child: PaneId, parent: PaneId) {
        self.session.set_parent_for_test(child, Some(parent));
    }

    /// What the pane in front of the window says now, and whether it says that something went wrong: where a reply that could not be carried leaves its word.
    pub(crate) fn note_in_front_for_test(&self) -> Option<(String, bool)> {
        let id = self.tabs.get(self.active)?.focused;
        self.panes.get(&id)?.note.as_ref().map(|note| (note.text.clone(), note.bad))
    }
}
