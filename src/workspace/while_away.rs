//! What the window knows of each pane for the list of what happened while away (`while_away`, `shell/while_away.rs`): the markers of what was seen, which only the panes keep.
//! Nothing is kept here either: the answers are read from the panes at each ask.

use super::*;

/// What a pane says beyond what the rail's roster has of it.
pub(crate) struct AwayRead {
    pub key: rail::Key,
    /// The server that numbered the pane: its numbers start again when a server does.
    pub server: u64,
    /// The pane rang while nobody looked and has not been looked at since (`Pane::attention`), and the ring is not one that the person put on by hand to come back to
    /// (`Mark as unread`: that is the person's own note and not news).
    pub unseen: bool,
    /// The person is looking at the pane now: it is in front, in a window that is in front.
    pub in_view: bool,
    /// The tab of the pane is muted (`tab_mute.rs`): the rail's own bell is the roster's word.
    pub tab_muted: bool,
    /// The project its folder is in, as the window names it, and where it is.
    pub project: Option<(String, PathBuf)>,
    /// How many messages of the agent came after the last look at the pane's Thread.
    pub news: usize,
}

impl Workspace {
    /// What every pane says of what was seen, for the list of what happened while away.
    pub(crate) fn away_reads(&self, cx: &gpui_kit::App) -> Vec<AwayRead> {
        let server = self.session.server_id();
        self.panes
            .iter()
            .map(|(id, pane)| AwayRead {
                key: (self.machine.clone(), *id),
                server,
                unseen: pane.attention && !self.unread_by_hand(*id),
                in_view: pane.in_front_since.is_some(),
                tab_muted: self.pane_muted(*id),
                project: pane.project.as_ref().map(|found| (self.config.project_label(&found.root), found.root.clone())),
                news: pane.chat.as_ref().map_or(0, |chat| chat.read(cx).said_since_seen(cx)),
            })
            .collect()
    }

    /// Whether the palette has a row for the list: a pane that rang while nobody looked, an agent that waits where the person is not looking, or another computer that is open and may
    /// have either (as for the runs of the automations, the row stays where it cannot tell). With none of them the row is left out, and the list says so if it is asked for anyway.
    pub(crate) fn may_have_news_while_away(&self, cx: &gpui_kit::App) -> bool {
        // A live question can be queued while the agent still says idle. Use the same queue as the card, including its acknowledgement.
        if self.machines.read(cx).chips.len() > 1 {
            return true;
        }
        self.panes.iter().any(|(id, pane)| {
            pane.in_front_since.is_none() && !self.pane_muted(*id) && (pane.attention || self.queue_view.get(id).is_some_and(crate::waiting::Standing::needs_you))
        })
    }

    /// A project for a pane, as the folder it is in is found (a test says where the project is without a disk).
    #[cfg(all(test, feature = "offscreen"))]
    pub(crate) fn set_project_for_test(&mut self, pane: PaneId, root: &str) {
        if let Some(pane) = self.panes.get_mut(&pane) {
            pane.project = Some(projects::Found::new(PathBuf::from(root), Some("main".to_string())));
        }
    }

    /// The pane is marked, as a bell that nobody was there to see marks it.
    #[cfg(all(test, feature = "offscreen"))]
    pub(crate) fn ring_for_test(&mut self, pane: PaneId) {
        if let Some(pane) = self.panes.get_mut(&pane) {
            pane.attention = true;
            pane.in_front_since = None;
        }
    }

    /// Whether the pane carries the ring of news that nobody has looked at.
    #[cfg(all(test, feature = "offscreen"))]
    pub(crate) fn rings_for_test(&self, pane: PaneId) -> bool {
        self.panes.get(&pane).is_some_and(|pane| pane.attention)
    }
}
