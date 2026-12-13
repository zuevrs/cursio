//! Why closing a tab that is not the one in front asks (b4154). The tab in front is looked at: closing it asks for what it always did, the agents of it that work or wait for the person
//! (`close_ask.rs`). A tab that is not in front, and a pane of one, is a place where something may have come since the person was there, and closing it asks about that as well. The card is the
//! same card, and each reason is a line of it:
//!
//! - an agent waits for the person (`Stand::Waiting`), and one is still working (`Stand::Working`), as in any tab;
//! - an agent ended its turn and the person has not looked yet: an answer that was not seen (`Stand::Unseen`), or a failure that was not seen (`Stand::Failed`, and `Stand::Limit` where it stopped at the limit of its plan);
//! - the person marked the pane as unread (`Stand::Marked`, `unread_marks.rs`);
//! - a pane that is no agent's rang, or a program in it ended, since the person looked: new output (`Stand::Output`).
//!
//! The last three are the one flag that the window rings a pane for (`Pane::attention`, what the dot of the tab is drawn from and what Mark as read puts out), told apart by whose it is: an
//! agent's own end, the person's mark, a shell's. The tab that is looked at has none of them to be asked about: the person is looking.
//!
//! The question, for one pane, is `reasons`, which reads only the facts of the pane (`Facts`), so that each case is pinned without a window.

use super::close_ask::{Line, Stand};
use super::tab_ops::Busy;
use super::*;

/// What closing says as a line when a tab that was not looked at asks and the card cannot be opened for it.
const NEWS_ASKS: &str = tr_const!("There is something in it that you have not looked at. Close it again to confirm");

/// What the question knows of one pane of the tab that is closed.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct Facts {
    pub pane: PaneId,
    /// What the card calls the pane.
    pub who: String,
    /// How the agent in it is busy, where one is: it waits for the person, or it works.
    pub busy: Option<Busy>,
    /// Whether the pane is an agent's.
    pub agent: bool,
    /// Whether the window rings for the pane: it rang, or its agent ended, while nobody looked.
    pub rings: bool,
    /// Whether it rings because the person marked it.
    pub by_hand: bool,
    /// How an agent that rings ended, which is what its line says: it finished (`Unseen`), failed (`Failed`) or stopped at the limit of its plan (`Limit`).
    pub ended: Stand,
}

/// The lines that closing names for the panes whose facts are `panes`, in the order the panes came in (`close_ask::rows` puts them in the order they are read).
///
/// A tab that is `in_front` is asked about for what it always was: the agents that wait or work, and, beside one of those, an agent that ended while nobody looked. Any other tab is asked
/// about for all five reasons, and a pane that has no reason has no line. A pane that rings because the person marked it has one line for that, and none for the ring as well; an agent at
/// work or waiting has its line for that and none for a ring that its own work explains.
pub(super) fn reasons(in_front: bool, panes: &[Facts]) -> Vec<Line> {
    let line = |facts: &Facts, stand: Stand| Line { pane: facts.pane, who: facts.who.clone(), stand };
    let mut lines: Vec<Line> = panes.iter().filter_map(|facts| facts.busy.map(|busy| line(facts, Stand::of(busy)))).collect();
    if in_front {
        // Nothing but what is busy is a reason where the person is looking, and an agent that ended unseen is named only beside one that is.
        if !lines.is_empty() {
            let ended: Vec<Line> = panes.iter().filter(|facts| facts.busy.is_none() && facts.rings && facts.agent && !facts.by_hand).map(|facts| line(facts, facts.ended)).collect();
            lines.extend(ended);
        }
        return lines;
    }
    for facts in panes {
        if facts.by_hand {
            lines.push(line(facts, Stand::Marked));
        } else if facts.rings && facts.busy.is_none() {
            lines.push(line(facts, if facts.agent { facts.ended } else { Stand::Output }));
        }
    }
    lines
}

/// How the agent of a pane ended its turn, as its line says it: the card of the Board says `Failed` of a run that stopped with an error, so the question does not say it finished.
fn ended_as(agent: Option<&rail::Agent>) -> Stand {
    match agent {
        Some(agent) if rail::stopped_at_limit(agent.look, agent.message.as_deref()) => Stand::Limit,
        Some(agent) if agent.look == rail::Look::Error => Stand::Failed,
        _ => Stand::Unseen,
    }
}

impl Workspace {
    /// Whether the tab at `ix` is the one the person is looking at: the tab in front. A pane of it is looked at too, whether or not the keyboard is in it.
    pub(super) fn tab_is_in_front(&self, ix: usize) -> bool {
        ix == self.active
    }

    /// What the question knows of each of `leaves`, in their order.
    fn close_facts(&self, leaves: &[PaneId], cx: &gpui_kit::App) -> Vec<Facts> {
        let agents = self.agents(cx);
        leaves
            .iter()
            .filter_map(|&pane| {
                let view = self.panes.get(&pane)?;
                let busy = self.busy_in(&[pane], cx).pop();
                let agent = agents.iter().find(|agent| agent.key.1 == pane);
                let who = match (&busy, agent) {
                    (Some((_, who)), _) => who.clone(),
                    (None, Some(agent)) => agent.name.clone(),
                    (None, None) => self.pane_name(pane, cx),
                };
                Some(Facts { pane, who, busy: busy.map(|(state, _)| state), agent: agent.is_some(), rings: view.attention, by_hand: self.unread_by_hand(pane), ended: ended_as(agent) })
            })
            .collect()
    }

    /// The programs and the panes that closing `leaves` of the tab at `ix` would name (`ask_to_close`): nothing where nothing is a reason.
    pub(super) fn close_lines(&self, ix: usize, leaves: &[PaneId], cx: &gpui_kit::App) -> Vec<Line> {
        reasons(self.tab_is_in_front(ix), &self.close_facts(leaves, cx))
    }

    /// What the card names when closing `leaves` of the tab at `ix` is asked: what `close_lines` says, and, after it, the agents that these panes started that are at work or wait for the person, in
    /// whatever panes they stand, since the server ends a pane together with every pane it began (`Request::Close`) and the person would otherwise not know what else goes.
    pub(super) fn close_card_lines(&self, ix: usize, leaves: &[PaneId], cx: &gpui_kit::App) -> Vec<Line> {
        let mut facts = self.close_facts(leaves, cx);
        facts.extend(self.started_facts(leaves, cx));
        let mut lines = reasons(self.tab_is_in_front(ix), &facts);
        lines.extend(self.work_lines(leaves, cx));
        lines
    }

    /// The lines for what runs in `leaves` that is no agent's turn: a program in front of a shell, and a command that the agent of a Thread left going. They are named in any tab, the
    /// one in front too: the person looking at a tab does not know what its shell is running.
    fn work_lines(&self, leaves: &[PaneId], cx: &gpui_kit::App) -> Vec<Line> {
        let mut lines = Vec::new();
        let roster = self.agents(cx);
        for &pane in leaves {
            lines.extend(self.program_in(&roster, pane, cx).map(|who| Line { pane, who, stand: Stand::Program }));
            lines.extend(self.commands_left_in(pane, cx).into_iter().map(|who| Line { pane, who, stand: Stand::Left }));
        }
        lines
    }

    /// What the question knows of the panes that `leaves` started, and those that these started, which closing ends with them though they are not among `leaves`: each that works or waits.
    fn started_facts(&self, leaves: &[PaneId], cx: &gpui_kit::App) -> Vec<Facts> {
        let mut started: Vec<PaneId> = leaves.iter().flat_map(|&leaf| self.started_by(leaf)).filter(|pane| !leaves.contains(pane)).collect();
        started.sort_unstable();
        started.dedup();
        started
            .into_iter()
            .filter_map(|pane| {
                let (busy, who) = self.busy_in(&[pane], cx).pop()?;
                Some(Facts { pane, who, busy: Some(busy), agent: true, rings: false, by_hand: false, ended: Stand::Unseen })
            })
            .collect()
    }

    /// What closing the panes `leaves` of the tab at `ix` asks as a line, because something in them was not looked at: where the card cannot be opened it is the line that is said. It comes
    /// after the asks that closing had before (`request_close_tab_with`, `request_close_pane`), and the tab in front never has it.
    pub(super) fn news_asks(&self, ix: usize, leaves: &[PaneId], cx: &gpui_kit::App) -> Option<String> {
        if self.tab_is_in_front(ix) {
            return None;
        }
        (!self.close_lines(ix, leaves, cx).is_empty()).then(|| tr!(NEWS_ASKS).to_string())
    }
}
