//! The shells of the tabs that are not in front are started behind the window, not with it.
//!
//! When the session server was replaced (the machine was restarted), `restore` makes every saved pane again, and each plain shell asked the server to start one within a quarter
//! of a second: with two hundred tabs that was two hundred programs, each writing its first prompt into a window that had not drawn yet, and the first seconds of the app were
//! spent on them (`CURSIO_START_LOG`: 214 shells alive after four seconds, the window thread late by up to 0.7 s in the first one). A tab that no one looks at does not need its
//! shell yet: the panes of the tab in front start as before (they are drawn at once), the others wait (`Terminal::hold_until_wanted`) and are started when their tab comes to the
//! front, when they are drawn, or in turn, one after another, a few seconds after the window is up, the nearest tabs first. The agents are not held here: they have their own
//! line (`carry_on`).

use super::*;

/// How long after the window is up the slow line that starts the held shells begins, and the pause between two of them.
const DRIP_AFTER: Duration = Duration::from_secs(3);
const DRIP: Duration = Duration::from_millis(250);

impl Workspace {
    /// Holds the shells of the tabs that are not in front, and has them started one at a time behind the window. Panes that were attached (the server kept them) are not
    /// waiting for a start and are left as they are.
    pub(super) fn hold_back_hidden_shells(&mut self, cx: &mut Context<Self>) {
        if self.machine.is_some() || self.tabs.len() < 2 {
            return;
        }
        let mut line: Vec<(usize, usize, PaneId)> = Vec::new();
        for (ix, tab) in self.tabs.iter().enumerate() {
            if ix == self.active {
                continue;
            }
            for (place, id) in self.float.panes(tab).into_iter().enumerate() {
                let held = self.panes.get(&id).is_some_and(|pane| pane.terminal.update(cx, |terminal, _| terminal.hold_until_wanted()));
                if held {
                    line.push((ix.abs_diff(self.active), place, id));
                }
            }
        }
        if line.is_empty() {
            return;
        }
        line.sort();
        let order: Vec<PaneId> = line.into_iter().map(|(_, _, id)| id).collect();
        cx.spawn(async move |this, cx| {
            cx.background_executor().timer(DRIP_AFTER).await;
            for id in order {
                if this.update(cx, |this, cx| this.start_held_shell(id, cx)).is_err() {
                    return;
                }
                cx.background_executor().timer(DRIP).await;
            }
        })
        .detach();
    }

    /// The shells that this window holds back and has not yet asked the server for, as the numbers of their panes (`State::unstarted`). The server does not have such a pane, and a layout
    /// that names it would be read by a window that comes back to that server as the name of a pane that was closed, and the tab would be let go: so the layout says which they are
    /// (`restore`). On another computer nothing is held back, and nothing is said.
    pub(super) fn unstarted_saved(&self, cx: &gpui_kit::App) -> Vec<u32> {
        if self.machine.is_some() {
            return Vec::new();
        }
        let mut panes: Vec<u32> = self.panes.iter().filter(|(_, pane)| pane.terminal.read(cx).is_held_until_wanted()).map(|(id, _)| *id).collect();
        panes.sort_unstable();
        panes
    }

    /// Starts the shell of the pane `id` if it was held back until it is wanted.
    fn start_held_shell(&mut self, id: PaneId, cx: &mut Context<Self>) {
        if let Some(pane) = self.panes.get(&id) {
            pane.terminal.update(cx, |terminal, cx| terminal.start_when_wanted(cx));
        }
    }

    /// The panes of the tab in front are wanted: their shells are started now, where they were held back. Called wherever the focus goes to a tab or a pane (`focus_current`).
    pub(super) fn start_shells_in_front(&mut self, cx: &mut Context<Self>) {
        let Some(tab) = self.tabs.get(self.active) else { return };
        for id in self.float.panes(tab) {
            if self.panes.get(&id).is_some_and(|pane| pane.terminal.read(cx).is_held_until_wanted()) {
                self.start_held_shell(id, cx);
            }
        }
    }
}
