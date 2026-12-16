//! The file of the rows above a Thread's session (`chat_kept`) lives as long as a Thread can come back to it: a pane that is open, and a tab that
//! can be reopened. What lets go of both lets go of the file (`fix176_thread_across_agents`, t4). A folder that holds more files than
//! `chat_kept::MOST_FILES` lets go of the oldest, whatever became of their Threads.

use super::*;

impl Workspace {
    /// The session whose file holds the rows above the Thread of `pane`, before the pane is let go of.
    pub(super) fn kept_session_of(&self, pane: PaneId, cx: &gpui_kit::App) -> Option<String> {
        self.panes.get(&pane).and_then(|held| held.terminal.read(cx).kept_session().map(str::to_string))
    }

    /// The file of `session` goes unless the Thread can still come back to it: a pane has the session open, or a closed tab that can be reopened has it. The file
    /// of the window's own notes of the Thread (`chat::kept_notes`) goes with it, and so do the file of the cards of its reviews (`chat_ui::reviewer::forget`) and the file of the rows that were open in it (`chat_ui::open_rows::forget`), and the file of the place it was read at (`chat_ui::reading_file::forget_session`).
    pub(super) fn forget_kept(&self, session: &str, cx: &gpui_kit::App) {
        let open = self.panes.values().any(|held| held.terminal.read(cx).session() == Some(session));
        let reopenable = self.closed.iter().any(|closed| closed.session.as_deref() == Some(session));
        if !open && !reopenable {
            crate::chat_kept::forget(session);
            crate::chat::kept_notes::forget(session);
            crate::chat_ui::reviewer::forget(session);
            crate::chat_ui::open_rows::forget(session);
            crate::chat_ui::reading_file::forget_session(session);
        }
    }
}
