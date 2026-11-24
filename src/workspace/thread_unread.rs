//! `Mark as unread`, a line of the head menu of a pane that shows a Thread (b3289, as Cursor's menu of a chat has it): a press brings the `New` line of the Thread back over the work that
//! the agent did in its last turn (`ChatView::mark_unread`). Nothing is written to a disk and nothing is said to the agent.

use super::*;

impl Workspace {
    /// Whether the pane shows a Thread whose last turn has work that the reader's look has passed, which is when there is a `New` line to bring back.
    pub(super) fn can_mark_thread_unread(&self, id: PaneId, cx: &gpui_kit::App) -> bool {
        self.panes.get(&id).is_some_and(|pane| pane.shows_chat() && pane.chat.as_ref().is_some_and(|chat| chat.read(cx).can_mark_unread(cx)))
    }

    /// The Thread of pane `id` is marked as not seen. Where the pane is gone, shows no Thread or has nothing to mark, nothing happens.
    pub(super) fn mark_thread_unread(&mut self, id: PaneId, cx: &mut Context<Self>) {
        let Some(chat) = self.panes.get(&id).filter(|pane| pane.shows_chat()).and_then(|pane| pane.chat.clone()) else { return };
        chat.update(cx, |chat, cx| chat.mark_unread(cx));
    }
}
