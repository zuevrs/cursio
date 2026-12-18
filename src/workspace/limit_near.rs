//! The earlier line of a limit, in the Thread (b2780, `limits::near`): where a person already reads what a limit says, the Thread of the agent whose plan it is, one plain note says that a window of
//! it is `NEAR_PERCENT` used, before the limit is hit. Told once for each window of the limit (the next five hours are a new window), by the agent's own numbers (`limits::shown`, the ones the bars
//! draw), and only to the Thread the person has in front of them and that is at rest: a line put into a turn that is running, or into a Thread nobody looks at, is read by nobody. The switch is
//! `limit_near` of the file (Settings, Notifications, `Say when a limit is near`); while it is off nothing is told and nothing is marked as told, so turning it on says what is near then.

use super::*;
use crate::limits::near::{self, Near, Span};

/// What the Thread says of a window that is near: how much is used, or how much is left where the person asked the bars to say that (`limits::showing_left`), and when it resets.
pub(super) fn line(near: &Near, left: bool) -> String {
    let window = match near.span {
        Span::Five => tr!("5-hour limit"),
        Span::Week => tr!("Weekly limit"),
        Span::Month => tr!("Monthly limit"),
    };
    if left {
        tr_f!("{window} has {left}% left. It resets in {resets_in} ({at}).", window = window, left = 100u32.saturating_sub(near.percent), resets_in = near.resets_in, at = near.at)
    } else {
        tr_f!("{window} is {percent}% used. It resets in {resets_in} ({at}).", window = window, percent = near.percent, resets_in = near.resets_in, at = near.at)
    }
}

impl Workspace {
    /// Asks the agents that can tell their plans by themselves, once a tick of the window (`look_at_limits_at`): of the agents that are switched on, here and not signed out, at most one that is due
    /// (`limits::at_hand::by_itself`: when the window opens, when the person comes back to it, then about every nine minutes while it is in front; never one agent twice in five minutes, never two questions at once,
    /// and nothing in a test, a script or a picture). The numbers are read on this Mac, so a window that is another computer's asks nothing. Whether a question was started.
    pub(super) fn ask_limits_by_itself(&mut self) -> bool {
        // The list of the agents that are switched on is made from what the window knows of the programs on this computer: it is not made for a tick that could ask nobody.
        if self.machine.is_some() || !crate::limits::at_hand::could_ask_by_itself() {
            return false;
        }
        let agents = self.agents_on();
        let on: Vec<&'static str> = crate::limits::at_hand::TELLERS
            .iter()
            .map(|teller| teller.product.name())
            .filter(|who| agents.iter().any(|(name, signed_out)| !signed_out && crate::agents::same_agent(name, who)))
            .collect();
        crate::limits::at_hand::by_itself(&on).is_some()
    }

    /// Looks at what the agents said of their limits, once a tick of the window (`look_at_limits_at`).
    pub(super) fn look_at_near_limits(&mut self, now: i64, cx: &mut Context<Self>) {
        // What the agents said is not read for a person who turned the line off, or for a window that is another Computer's.
        if !self.config.limit_near || self.machine.is_some() {
            return;
        }
        let shown = crate::limits::shown();
        let offset = crate::limits::clock().1;
        self.look_at_near_limits_with(&shown, now, offset, cx);
    }

    /// What `look_at_near_limits` does with `shown` at the time `now` on a clock `offset` seconds ahead of UTC. How many lines it put in the Thread: none where the switch is off, where the
    /// window is another Computer's (the numbers are read on this Mac), where the Thread in front is not at rest or is not one that shows its conversation, where it runs on another account than the one
    /// the numbers are of (`limits::feed_is_of`), or where its agent has no window near that was not told.
    pub(crate) fn look_at_near_limits_with(&mut self, shown: &crate::limits::Shown, now: i64, offset: i64, cx: &mut Context<Self>) -> usize {
        if !self.config.limit_near || self.machine.is_some() {
            return 0;
        }
        let Some(pane) = self.focused_pane().filter(|pane| pane.shows_chat()) else { return 0 };
        let terminal = pane.terminal.clone();
        let (who, account) = match terminal.read(cx).chat() {
            Some(log) if log.ready && !log.over && log.working.is_none() => (log.who.clone(), log.declared.as_ref().map(|said| said.account.clone())),
            _ => return 0,
        };
        // What the agents said is of the account in use: a Thread that runs on another is not near the end of THAT plan, and is told nothing of this one.
        let Some((agent, told)) = near::told_by(shown, &who).filter(|_| crate::limits::feed_is_of(&who, account.as_deref())) else { return 0 };
        let windows = near::near(told, now, offset);
        if windows.is_empty() {
            return 0;
        }
        self.limit_waits.near.ensure_open();
        let fresh: Vec<Near> = windows.into_iter().filter(|window| self.limit_waits.near.is_new(agent, window)).collect();
        let left = crate::limits::showing_left();
        for window in &fresh {
            self.limit_waits.near.remember(agent, window);
            terminal.update(cx, |terminal, cx| terminal.note_plainly(&line(window, left), cx));
        }
        fresh.len()
    }
}
