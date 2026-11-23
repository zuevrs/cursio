//! Mark as read and Mark as unread (b3705): the line in the menu of an agent's row that says whether what the agent did was looked at, and what the two lines do.
//!
//! The window rings for an agent that finished, failed or asked while nobody was looking: `Pane::attention`, which is the dot of its tab, the count of the dock and what the jump
//! key goes to. Looking at the pane puts the ring out. Mark as read puts it out without the look; Mark as unread rings it again for an agent that was looked at, so that it is one to
//! go back to. An agent at work has neither line (it has said nothing yet that could be read), and the agent in front has no line to mark it as unread (the next frame looks at it).

use super::*;

/// How an agent that has a pane can be marked.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(in crate::workspace) enum Mark {
    /// What it did was not looked at: the line says "Mark as read".
    Read,
    /// What it did was looked at: the line says "Mark as unread".
    Unread,
}

impl Workspace {
    /// How the agent of the pane can be marked, and none where it cannot: a pane that is no agent's, an agent at work, and the agent in front once it was looked at.
    pub(in crate::workspace) fn read_mark_of(&self, pane: PaneId, cx: &gpui_kit::App) -> Option<Mark> {
        let agent = self.agents(cx).into_iter().find(|agent| agent.key.1 == pane)?;
        let rings = self.panes.get(&pane)?.attention;
        let in_front = self.tabs.get(self.active).is_some_and(|tab| tab.focused == pane);
        match agent.look {
            rail::Look::Working => None,
            // What finished stays done until it is looked at.
            rail::Look::Done => Some(Mark::Read),
            _ if rings => Some(Mark::Read),
            rail::Look::Idle if !in_front => Some(Mark::Unread),
            _ => None,
        }
    }

    /// The line of the menu of the pane's head for the mark that its agent can be given.
    pub(in crate::workspace) fn read_line(&self, pane: PaneId, cx: &gpui_kit::App) -> Option<crate::workspace::menus::MenuLine> {
        let (label, key, what, icon) = match self.read_mark_of(pane, cx)? {
            Mark::Read => (tr!("Mark as read"), "mark-read", crate::workspace::PaneDo::MarkRead, assets::BELL),
            Mark::Unread => (tr!("Mark as unread"), "mark-unread", crate::workspace::PaneDo::MarkUnread, assets::BELL_DOT),
        };
        Some(crate::workspace::menus::MenuLine::new(label, key, "", crate::workspace::menus::LineDo::Pane(what)).with_icon(icon))
    }

    /// Mark as read: the window does not ring for the pane any more. What it said of how it ended is let go of, as it is when the pane is looked at (`clear_status`); a question is not,
    /// for it waits for an answer and the mark is none.
    pub(in crate::workspace) fn mark_pane_read(&mut self, pane: PaneId, cx: &mut Context<Self>) {
        let Some(entry) = self.panes.get_mut(&pane) else {
            return;
        };
        entry.attention = false;
        let ended = entry.terminal.read(cx).status.as_ref().is_some_and(|status| matches!(status.state, crate::wire::AgentState::Done | crate::wire::AgentState::Error));
        if ended {
            entry.terminal.update(cx, |terminal, cx| terminal.acknowledge(cx));
        }
        self.report_attention(cx);
        cx.notify();
    }

    /// Mark as unread: the window rings for the pane again, as it does for an agent that finished while nobody was there.
    pub(in crate::workspace) fn mark_pane_unread(&mut self, pane: PaneId, cx: &mut Context<Self>) {
        if let Some(entry) = self.panes.get_mut(&pane) {
            entry.attention = true;
        }
        self.report_attention(cx);
        cx.notify();
    }
}
