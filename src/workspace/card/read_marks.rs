//! Mark as read and Mark as unread (b3705; on every pane that is no page, b4146): the line in the menu of a pane's head that says whether what the pane did was looked at, and what the two lines do.
//!
//! The window rings for an agent that finished, failed or asked while nobody was looking: `Pane::attention`, which is the dot of its tab, the count of the dock and what the jump
//! key goes to. Looking at the pane puts the ring out. Mark as read puts it out without the look; Mark as unread rings it again for a pane that was looked at, so that it is one to
//! go back to, and the file keeps it over a restart (`workspace/unread_marks.rs`). A Terminal that runs no agent and a Browser have the two lines as an agent has: the ring is theirs only
//! by the person's hand. An agent at work has neither line (it has said nothing yet that could be read), and a page of a new tab has none (nothing was chosen on it).

use super::*;

/// How a pane can be marked.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(in crate::workspace) enum Mark {
    /// It rings: the line says "Mark as read".
    Read,
    /// It does not ring: the line says "Mark as unread".
    Unread,
}

impl Workspace {
    /// How the pane can be marked, and none where it cannot: a page of a new tab, an agent at work, and an agent that waits for the person without a ring (its ask is answered, not read).
    pub(in crate::workspace) fn read_mark_of(&self, pane: PaneId, cx: &gpui_kit::App) -> Option<Mark> {
        let entry = self.panes.get(&pane)?;
        let rings = entry.attention;
        let Some(agent) = self.agents(cx).into_iter().find(|agent| agent.key.1 == pane) else {
            // A pane that runs no agent rings by the person's hand alone.
            return (!entry.page).then_some(if rings { Mark::Read } else { Mark::Unread });
        };
        match agent.look {
            rail::Look::Working => None,
            // What finished stays done until it is looked at.
            rail::Look::Done => Some(Mark::Read),
            _ if rings => Some(Mark::Read),
            rail::Look::Idle => Some(Mark::Unread),
            _ => None,
        }
    }

    /// Whether the pane can be marked as unread now: the key, the palette and the line of the menu of a tab are offered where it can.
    pub(in crate::workspace) fn can_mark_unread(&self, pane: PaneId, cx: &gpui_kit::App) -> bool {
        self.read_mark_of(pane, cx) == Some(Mark::Unread)
    }

    /// The line of the menu of the pane's head for the mark that it can be given.
    pub(in crate::workspace) fn read_line(&self, pane: PaneId, cx: &gpui_kit::App) -> Option<crate::workspace::menus::MenuLine> {
        let (label, key, what, icon) = match self.read_mark_of(pane, cx)? {
            Mark::Read => (tr!("Mark as read"), "mark-read", crate::workspace::PaneDo::MarkRead, assets::BELL),
            Mark::Unread => (tr!("Mark as unread"), "mark-unread", crate::workspace::PaneDo::MarkUnread, assets::BELL_DOT),
        };
        Some(crate::workspace::menus::MenuLine::new(label, key, "", crate::workspace::menus::LineDo::Pane(what)).with_icon(icon))
    }

    /// Mark as read: the window does not ring for the pane any more, and the file does not keep a mark for it. What it said of how it ended is let go of, as it is when the pane is
    /// looked at (`clear_status`); a question is not, for it waits for an answer and the mark is none.
    pub(in crate::workspace) fn mark_pane_read(&mut self, pane: PaneId, cx: &mut Context<Self>) {
        let Some(entry) = self.panes.get_mut(&pane) else {
            return;
        };
        entry.attention = false;
        let ended = entry.terminal.read(cx).status.as_ref().is_some_and(|status| matches!(status.state, crate::wire::AgentState::Done | crate::wire::AgentState::Error));
        if ended {
            entry.terminal.update(cx, |terminal, cx| terminal.acknowledge(cx));
        }
        self.forget_unread(pane);
        self.report_attention(cx);
        cx.notify();
    }

    /// Mark as unread: the window rings for the pane again, as it does for an agent that finished while nobody was there, and the file keeps the mark over a restart. A pane that is in front
    /// is not looked at until it has been left (`workspace/unread_marks.rs`).
    pub(in crate::workspace) fn mark_pane_unread(&mut self, pane: PaneId, cx: &mut Context<Self>) {
        self.put_unread(pane);
        self.report_attention(cx);
        cx.notify();
    }
}
