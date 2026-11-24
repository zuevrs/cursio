//! `Reset terminal` of a pane: the screen that a program left in a state no program will put right is made new (`Terminal::reset`). The line of the pane's menu, the command of the palette and the
//! tool of the head (which is off until a person turns it on) all come here. A Thread has no screen, a browser's pane has none either, and the page of a new tab has no terminal to speak of.

use super::*;

impl Workspace {
    /// Whether the pane has a terminal screen of its own to reset.
    pub(super) fn can_reset_terminal(&self, id: PaneId) -> bool {
        self.panes.get(&id).is_some_and(|pane| !pane.page && pane.browser.is_none() && !pane.shows_chat())
    }

    /// Makes the terminal of the pane new and says so in the corner of the pane.
    pub(super) fn reset_pane_terminal(&mut self, id: PaneId, cx: &mut Context<Self>) {
        if !self.can_reset_terminal(id) {
            return;
        }
        if let Some(pane) = self.panes.get(&id) {
            pane.terminal.read(cx).reset();
        }
        self.say(id, tr!("Terminal reset").to_string(), false, cx);
        cx.notify();
    }
}
