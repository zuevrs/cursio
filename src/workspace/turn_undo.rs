//! "Undo the Last Turn" of the palette: the chat in front, when its last turn was kept with checkpoints and changed files, opens the sheet
//! over the chat in which that turn is taken back (the same sheet that the Undo under the turn opens).

use super::*;

impl Workspace {
    /// The chat in front, when it has a last turn that can be taken back.
    pub(super) fn turn_to_undo(&self, cx: &gpui_kit::App) -> Option<Entity<ChatView>> {
        let chat = self.focused_pane().filter(|pane| pane.shows_chat()).and_then(|pane| pane.chat.clone())?;
        chat.read(cx).can_undo_last_turn(cx).then_some(chat)
    }

    pub(super) fn undo_last_turn(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(chat) = self.turn_to_undo(cx) {
            chat.update(cx, |chat, cx| chat.undo_last_turn(window, cx));
        }
    }
}
