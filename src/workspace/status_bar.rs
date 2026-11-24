//! The status bar of the Thread, on the window's side (`chat_ui::branch_chip`, b3559): the switch `Show the status bar in a Thread` of the settings is told to every Thread that is open, so that the
//! chain of where it works and the chips of where it runs come and go with the switch and need no restart. A Thread that is made later reads the config when it is made.

use super::*;

impl Workspace {
    /// Every Thread that is open is told whether it draws the status bar: what the settings say now (`on`).
    pub(super) fn status_bar_told(&mut self, on: bool, cx: &mut Context<Self>) {
        for pane in self.panes.values() {
            if let Some(chat) = &pane.chat {
                chat.update(cx, |chat, cx| chat.set_show_status_bar(on, cx));
            }
        }
    }
}
