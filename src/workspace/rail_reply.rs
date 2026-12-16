//! The reply that a card of the rail hands over with its `Open in Thread` is on its way into the Thread of the pane (`chat_ui::card_reply` takes it into the field): the window finds the
//! Thread of the pane and gives it the words, once. Where the pane has no Thread to take them (a Terminal, a pane that was closed, one that is being signed in) nothing is changed, the reply
//! stays in the card, and the window says so quietly: the person saw the card go and would not know where the words went.

use super::*;
use crate::chat_ui::card_reply::Taken;
use crate::rail::hand_over::transfer::Handoff;

impl Workspace {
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
