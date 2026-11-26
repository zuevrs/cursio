//! Stop on the card of an agent at work (the owner's way A of `design10_board_card_acts`, 2026-10-21): a red `Stop` beside `Open` in the
//! foot of an open card in the Working lane. A press tells the agent as the window's own Stop does
//! (`interrupt_pane`: a Thread is cancelled, a Terminal agent is sent Esc), and the card then says `Stopping...` and dims the button until
//! the agent has stopped. If it has, the card moves by itself to where its state puts it; if it still works when `STOP_WAIT` is over, the
//! card says so in one amber line for `NOT_STOPPED_FOR`, its buttons live again, and stays in Working.
//!
//! The card's own code only asks this file three things: what a card offers (`board_stop_panes`), what its line says (`Stops::line`) and
//! what a press does (`board_stop`). What the state is, its words and its clock are plain data (`StopState`) that a test steps by hand.

use super::*;

/// How long a card waits for an agent that was sent Stop before it says that the agent did not stop. An agent that obeys says so in a
/// second or two; a person who pressed Stop is not made to look at a card for longer than this.
pub(super) const STOP_WAIT: Duration = Duration::from_secs(4);
/// How long the line that says it did not stop stays, with the buttons of the card live again.
pub(super) const NOT_STOPPED_FOR: Duration = Duration::from_secs(8);
/// How often the card looks at the panes it sent Stop to: the end of a wait is a time and not a word, and a card that nothing else
/// repaints would not show it.
const LOOK_EVERY: Duration = Duration::from_millis(250);

/// What the card's line and the button say while the agent has not stopped yet.
pub(super) const STOPPING: &str = tr_const!("Stopping\u{2026}");
/// What the card's line says when the wait is over and the agent still works.
pub(super) const NOT_STOPPED: &str = tr_const!("It did not stop. Open it to stop it yourself.");

/// How a Stop that was pressed on a card stands. The time is the motion clock's (`widgets::now`), which a test moves by hand.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(super) enum StopState {
    /// Nothing was pressed, or what was pressed is over.
    #[default]
    Idle,
    /// Pressed at `since`: the agent was told and the card waits for it to stop.
    Stopping { since: Instant },
    /// The wait ran out and the agent still worked: the card says so until `until`.
    DidNotStop { until: Instant },
}

/// What a card says of a Stop in the place of its sentence.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct Line {
    pub(super) words: &'static str,
    /// It is a warning and is drawn in the colour of one; `Stopping...` is only a state.
    pub(super) amber: bool,
}

impl StopState {
    /// The state after Stop was pressed at `now`. A press while one is waited for changes nothing: the button is dimmed, and a second Esc
    /// is an act of the agent's own (two of them open a menu in some).
    pub(super) fn pressed(self, now: Instant) -> StopState {
        match self {
            StopState::Stopping { .. } => self,
            StopState::Idle | StopState::DidNotStop { .. } => StopState::Stopping { since: now },
        }
    }

    /// The state after a look at `now`, where `working` says whether any pane that was sent Stop still works. An agent that stopped ends the
    /// whole of it, whichever line was on the card; one that still works is waited for, then said not to have stopped, then forgiven.
    pub(super) fn looked(self, now: Instant, working: bool) -> StopState {
        if !working {
            return StopState::Idle;
        }
        match self {
            StopState::Stopping { since } if now.saturating_duration_since(since) >= STOP_WAIT => {
                StopState::DidNotStop { until: since + STOP_WAIT + NOT_STOPPED_FOR }.looked(now, working)
            }
            StopState::DidNotStop { until } if now >= until => StopState::Idle,
            other => other,
        }
    }

    /// What the card says at `now`, in the place of its sentence. The line that says it did not stop ends by the clock and not by a look,
    /// so that it is gone in the frame that follows its end.
    pub(super) fn line(self, now: Instant) -> Option<Line> {
        match self {
            StopState::Idle => None,
            StopState::Stopping { .. } => Some(Line { words: tr!(STOPPING), amber: false }),
            StopState::DidNotStop { until } => (now < until).then_some(Line { words: tr!(NOT_STOPPED), amber: true }),
        }
    }

    /// The agent was told and is waited for: the button is dimmed and says so.
    pub(super) fn waits(self) -> bool {
        matches!(self, StopState::Stopping { .. })
    }

    /// Nothing is going on: the record of it can go.
    pub(super) fn is_idle(self) -> bool {
        self == StopState::Idle
    }
}

/// A pane of a card, as a Stop sees it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct Member {
    pub(super) pane: PaneId,
    pub(super) look: rail::Look,
    /// The pane that began this one, when an agent did (a Manager's helper): none for a pane a person opened.
    pub(super) began_by: Option<PaneId>,
}

/// The panes of a card that Stop goes to: every one of its own that works. A card that said `Stopping...` while one of its panes went on
/// would be telling the person that the agent had stopped when part of it had not. A helper that stands beside the Manager that began it,
/// in the same tab, is not the card's own: the card is the Manager's and stops the Manager. A helper in a tab of its own is a card of its
/// own, and that card stops it (stopping a helper from its Manager is the Manager's `agent_stop`).
pub(super) fn targets(members: &[Member]) -> Vec<PaneId> {
    let begun_here = |member: &Member| member.began_by.is_some_and(|parent| members.iter().any(|other| other.pane == parent));
    members.iter().filter(|member| member.look == rail::Look::Working && !begun_here(member)).map(|member| member.pane).collect()
}

/// What a look at the panes that a card sent Stop to finds: where the Stop stands now.
pub(super) fn after_look(stop: StopState, now: Instant, looks: &[(PaneId, rail::Look)]) -> StopState {
    stop.looked(now, looks.iter().any(|(_, look)| *look == rail::Look::Working))
}

/// The panes among `looks` that have stopped: the agent ended its turn or went quiet. One that asks or failed has not stopped, it has
/// something to say, and it stays where the person will see it.
pub(super) fn stopped(looks: &[(PaneId, rail::Look)]) -> Vec<PaneId> {
    looks.iter().filter(|(_, look)| matches!(look, rail::Look::Done | rail::Look::Idle)).map(|(pane, _)| *pane).collect()
}

/// A card that was sent Stop: its tab, the panes that were told (the card's panes at work at that moment), how it stands, and the
/// listening to those panes that lets the card be told the moment one of them says it is done.
struct Sent {
    tab: u64,
    panes: Vec<PaneId>,
    stop: StopState,
    _listening: Vec<Subscription>,
}

/// What the Board has sent Stop to, by tab. It goes with the overview, and so does the look that follows it.
#[derive(Default)]
pub(super) struct Stops {
    sent: Vec<Sent>,
    /// The look that goes on while any card waits or says that its agent did not stop.
    watch: Option<Task<()>>,
}

impl Stops {
    /// How the Stop of tab `tab` stands.
    pub(super) fn of(&self, tab: u64) -> StopState {
        self.sent.iter().find(|sent| sent.tab == tab).map_or(StopState::Idle, |sent| sent.stop)
    }

    /// What the card of tab `tab` says of its Stop at `now`, in the place of its sentence.
    pub(super) fn line(&self, tab: u64, now: Instant) -> Option<Line> {
        self.of(tab).line(now)
    }

    /// The button of tab `tab` that is waiting for its agent, if one is.
    pub(super) fn reading(&self, tab: u64) -> Option<Act> {
        self.of(tab).waits().then_some(Act::Stop)
    }

    /// Nothing is waited for and nothing is looked at: what a test asks once the last card's Stop is over.
    #[cfg(test)]
    pub(super) fn is_quiet(&self) -> bool {
        self.sent.is_empty() && self.watch.is_none()
    }
}

impl Workspace {
    /// The panes of the card of the tab at `ix` that Stop goes to (`targets`). None for a tab that is not at work.
    pub(super) fn board_stop_panes(&self, ix: usize, agents: &[rail::Agent]) -> Vec<PaneId> {
        let Some(tab) = self.tabs.get(ix) else {
            return Vec::new();
        };
        let members: Vec<Member> = self
            .badges(&self.float.panes(tab), agents)
            .iter()
            .map(|badge| Member { pane: badge.pane, look: badge.look, began_by: self.session.parent_pane(badge.pane) })
            .collect();
        targets(&members)
    }

    /// Stop was pressed on the card of the tab at `ix`: the panes of the card that work are told as the window's own Stop tells them, and
    /// the card says `Stopping...` until none works or the wait is over.
    pub(super) fn board_stop(&mut self, ix: usize, cx: &mut Context<Self>) {
        let Some(tab) = self.tabs.get(ix).map(|tab| tab.id) else {
            return;
        };
        if self.overview.as_ref().is_none_or(|overview| overview.board.stops.of(tab).waits()) {
            return;
        }
        let agents = self.agents(cx);
        let panes = self.board_stop_panes(ix, &agents);
        if panes.is_empty() {
            return;
        }
        for &pane in &panes {
            self.interrupt_pane(pane, cx);
        }
        let now = widgets::now();
        let Some(overview) = self.overview.as_mut() else {
            return;
        };
        let stop = overview.board.stops.of(tab).pressed(now);
        overview.board.stops.sent.retain(|sent| sent.tab != tab);
        // The window's own listening to a pane is the first to hear that it is done and marks it as wanting a look; this one is the second,
        // in the same turn of the events, and takes the mark away (`seen_after_stop`) before a frame is drawn with the card in Needs you.
        let _listening = panes
            .iter()
            .filter_map(|pane| self.panes.get(pane))
            .map(|pane| {
                cx.subscribe(&pane.terminal, |this, _, _: &crate::terminal::TerminalEvent, cx| {
                    this.board_stop_look(cx);
                })
            })
            .collect();
        if let Some(overview) = self.overview.as_mut() {
            overview.board.stops.sent.push(Sent { tab, panes, stop, _listening });
        }
        self.board_stop_watch(cx);
        cx.notify();
    }

    /// Starts the look that goes on while a card waits, if it is not going: it looks every `LOOK_EVERY` and ends when no card is left to look at.
    fn board_stop_watch(&mut self, cx: &mut Context<Self>) {
        let Some(overview) = self.overview.as_mut().filter(|overview| overview.board.stops.watch.is_none()) else {
            return;
        };
        overview.board.stops.watch = Some(cx.spawn(async move |this, cx| {
            loop {
                cx.background_executor().timer(LOOK_EVERY).await;
                let more = this.update(cx, |this, cx| this.board_stop_look(cx));
                if !more.unwrap_or(false) {
                    break;
                }
            }
        }));
    }

    /// Looks at the panes that cards were sent Stop to (`after_look`): a card whose agents have stopped is done with, and the wait of one
    /// that has run out says so. Whether any card is left.
    fn board_stop_look(&mut self, cx: &mut Context<Self>) -> bool {
        let now = widgets::now();
        let Some(overview) = self.overview.as_mut() else {
            return false;
        };
        let mut sent = std::mem::take(&mut overview.board.stops.sent);
        if sent.is_empty() {
            overview.board.stops.watch = None;
            return false;
        }
        let agents = self.agents(cx);
        let mut changed = false;
        let mut obeyed = Vec::new();
        for record in &mut sent {
            let looks: Vec<(PaneId, rail::Look)> = self.badges(&record.panes, &agents).iter().map(|badge| (badge.pane, badge.look)).collect();
            obeyed.extend(stopped(&looks));
            let stop = after_look(record.stop, now, &looks);
            // The line that says it did not stop ends by the clock: the card is drawn again for that too.
            changed |= stop != record.stop || record.stop.line(now) != stop.line(now);
            record.stop = stop;
        }
        // A card whose Stop is over (the agent stopped, or the amber line ran out) goes.
        sent.retain(|record| !record.stop.is_idle());
        let more = !sent.is_empty();
        if let Some(overview) = self.overview.as_mut() {
            overview.board.stops.sent = sent;
            if !more {
                overview.board.stops.watch = None;
            }
        }
        for pane in obeyed {
            self.seen_after_stop(pane, cx);
        }
        if changed {
            cx.notify();
        }
        more
    }

    /// A pane stopped because Stop was pressed on its card: what it said (`Interrupted by you.`) is not news to the person who pressed it,
    /// so it does not call for them in Needs you or in the count of the head. It is what the window does when the pane is in front of the
    /// person (`see_focused`); the agent's words stay on the card, which goes to the lane of its state.
    fn seen_after_stop(&mut self, pane: PaneId, cx: &mut Context<Self>) {
        if let Some(pane) = self.panes.get_mut(&pane).filter(|pane| pane.attention) {
            pane.attention = false;
            self.report_attention(cx);
            cx.notify();
        }
    }
}

#[cfg(test)]
#[path = "stop_tests.rs"]
mod tests;
