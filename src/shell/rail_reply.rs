//! The reply that a card of the rail offers as it opens the Thread (`rail_ui::offered::offer`): once the pane of the agent is in front, the words go to its Thread (`chat_ui::card_reply`
//! puts them in the field, or asks the person when the field has words of its own). Nothing here sends: the reply is a draft in the Thread as if it had been typed there.

use super::*;

impl Shell {
    /// The Thread of the agent at `key` was brought in front: what its card offered for it goes in. An agent that has nothing offered is left as it is, and a computer that is not open
    /// (the pane is shown when it is) has no Thread to take the words yet: the reply stays in the card, which has it still.
    pub(super) fn carry_card_reply(&mut self, key: &rail::Key, window: &mut Window, cx: &mut Context<Self>) {
        let Some((handoff, reply)) = crate::rail_ui::offered::take_offer(key) else {
            return;
        };
        match self.workspace_of(&key.0) {
            Some(workspace) => {
                workspace.update(cx, |workspace, cx| workspace.carry_card_reply(key.1, handoff, reply.text(), window, cx));
            }
            None => crate::rail_ui::offered::fail(&handoff),
        }
    }
}
