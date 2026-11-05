//! ⌘V with a picture and no words on the clipboard, in a Terminal pane (b858). A terminal pastes words only, so a screenshot used to give nothing at all,
//! while an agent's own screen reads the clipboard's picture itself when it is pressed Ctrl+V (Claude Code, Codex and OpenCode say so in their own
//! help). The pane's view says that it found a picture and no words (`TerminalViewEvent::PictureOnly`); the window, which knows what runs in each
//! pane, types the key where an agent runs and types nothing where a shell does (Ctrl+V in a shell quotes the next key). A window of another
//! computer types nothing either: the agent there reads that computer's clipboard, where the picture is not, and a Ctrl+V would only make it say
//! so or paste whatever else that clipboard holds.

use super::*;

impl Workspace {
    /// The pane `id` was asked to paste and the clipboard has a picture and no words: where its program is an agent (`pane_runs_agent`), Ctrl+V is
    /// typed for it, in the words of the screen's own mode. A Thread's field has its own paste and is not asked.
    pub(super) fn paste_picture_into_agent(&mut self, id: PaneId, cx: &mut Context<Self>) {
        if self.machine.is_some() {
            return;
        }
        let Some(pane) = self.panes.get(&id) else { return };
        if pane.shows_chat() || !self.pane_runs_agent(pane, cx) {
            return;
        }
        let view = pane.view.clone();
        view.update(cx, |view, cx| view.press_ctrl_v(cx));
    }
}
