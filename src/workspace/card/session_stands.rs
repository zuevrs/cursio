//! How an agent stands, as the funnel of the Sessions list asks for it (b3710; Cursor's filter shows its agents by how they stand): the ones that need the person, the ones at work,
//! the ones that finished and were not looked at, and the rest (an agent that is quiet, and every session that is over). The lines add up, as the agents' lines do, and none chosen is
//! all of them. How an agent stands is the one order of agents (`activity::Stand`), so the funnel and the rail never disagree about which of them needs the person.

use super::*;
use crate::activity::Stand;

/// The four ways the funnel asks for, in the order of its lines.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub(super) enum Posture {
    /// It asks, or it failed: it needs the person.
    Asks,
    /// It is at work.
    Works,
    /// It finished, or was marked as unread, and has not been looked at.
    Unseen,
    /// An agent that is quiet, and every session that is over.
    Rest,
    /// A session that was put out of the lists for a while (`session_sleep`): not an agent's way of standing, and not one of `ALL`, which count the agents that stand; the funnel
    /// has a line for it only where some session is snoozed, or the way is chosen.
    Snoozed,
}

impl Posture {
    /// The four, in the order of the funnel's lines.
    pub(super) const ALL: [Posture; 4] = [Posture::Asks, Posture::Works, Posture::Unseen, Posture::Rest];

    /// The way an agent that stands as `stand` says it does.
    pub(super) fn of(stand: Stand) -> Posture {
        match stand {
            Stand::NeedsYou | Stand::Failed => Posture::Asks,
            Stand::Running => Posture::Works,
            Stand::Unread => Posture::Unseen,
            Stand::Draft | Stand::Done => Posture::Rest,
        }
    }

    /// What the line of the funnel says.
    pub(super) fn words(self) -> &'static str {
        match self {
            Posture::Asks => tr!("Needs you"),
            Posture::Works => tr!("Working"),
            Posture::Unseen => tr!("Done, not seen"),
            Posture::Rest => tr!("The rest"),
            Posture::Snoozed => tr!("Snoozed"),
        }
    }

    /// What the scripted runs call the line, after `sessions-state-`.
    pub(super) fn slug(self) -> &'static str {
        match self {
            Posture::Asks => "asks",
            Posture::Works => "works",
            Posture::Unseen => "unseen",
            Posture::Rest => "rest",
            Posture::Snoozed => "snoozed",
        }
    }
}

impl Workspace {
    /// How an agent that has a row stands: by what it says (`rail::Look`) and by whether its pane is marked for a look, which is what Mark as unread does (`read_marks`). An
    /// agent that finished and was not looked at stands as unseen, as the rail keeps it until it is seen.
    pub(super) fn posture_of(&self, agent: &rail::Agent) -> Posture {
        let marked = self.panes.get(&agent.key.1).is_some_and(|pane| pane.attention);
        Posture::of(Stand::of(agent.look.state(), marked || agent.look == rail::Look::Done))
    }

    /// How many agents of the window stand each way (the order of `Posture::ALL`), with the `over` sessions that are over counted among the rest.
    pub(super) fn posture_counts(&self, root: &Path, over: usize, cx: &gpui_kit::App) -> [usize; 4] {
        let mut counts = [0usize; 4];
        for line in self.running_lines(root, cx) {
            counts[self.posture_of(&line.agent) as usize] += 1;
        }
        counts[Posture::Rest as usize] += over;
        counts
    }

    /// A line of the funnel for how an agent stands was pressed: the way is asked for, or let go of when it was asked for already.
    pub(super) fn choose_session_posture(&mut self, posture: Posture, cx: &mut Context<Self>) {
        let chosen = &mut self.files.card.states;
        if !chosen.remove(&posture) {
            chosen.insert(posture);
        }
        cx.notify();
    }
}
