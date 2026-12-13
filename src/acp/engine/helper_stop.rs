//! A Stop of ONE helper, for an agent whose card has a way of its own for it (`VendorAcpQuirks::helper_stop`; today the unified Cursor Agent, whose helper is a session of its own on the connection).
//!
//! The helper's row in the roster carries the Stop (`Subagent::can_stop`, set when the notice of its start was told). A press (`Input::StopTask`) asks the agent about THAT session and nothing else, and the row says
//! `Stopping` until the agent says that the helper has ended. The agent answers a `session/cancel` with nothing, so a helper that is still at work when `STOP_WITHIN` has passed is given its Stop back with one line
//! in the agent's name, so that a press never goes without a word. The Thread never ends the helper's row by its own guess.

use super::*;
use crate::vendors::HelperStop;

/// How long the agent has to say the end of a helper that it was asked to stop.
pub(super) const STOP_WITHIN: Duration = Duration::from_secs(10);

impl Engine {
    /// A press on the Stop of helper `helper` (`Input::StopTask`): the agent is asked about the helper's session, once at a time, for a helper that the roster says can be stopped and still runs. Whether the press was
    /// this one's: a row that is not such a helper (a background task's, a script's, a key) is left to `air_task_stop`.
    pub(super) fn helper_stop(&mut self, helper: &str, out: &mut Vec<Out>) -> bool {
        let Some(route) = self.vendor().and_then(|card| card.acp_quirks.helper_stop()) else { return false };
        // A helper is never the Thread's own session: a notice that named it so would have the press end the agent's own turn.
        let takes = self.session.as_deref() != Some(helper)
            && self.chat.roster.agents().iter().any(|row| row.id == helper && row.task_type.is_none() && row.can_stop && !row.stopping && !row.status.is_over());
        if !takes {
            return false;
        }
        match route {
            HelperStop::Cancel => out.push(Out::Agent(notice("session/cancel", json!({"sessionId": helper})))),
        }
        self.helper_stops.push((helper.to_string(), self.now + STOP_WITHIN));
        if self.chat.roster.stopping(helper, true) {
            let items = self.chat.roster.agents().to_vec();
            self.window(out, chat::Event::Subagents { items });
        }
        true
    }

    /// The agent said that helper `helper` has ended: a Stop that waited for it is answered.
    pub(super) fn helper_stop_over(&mut self, helper: &str) {
        self.helper_stops.retain(|(waiting, _)| waiting != helper);
    }

    /// Time passes: a helper (or a task of Air) that a Stop was sent for and that still runs when the time is out has its Stop back, and the agent's name says that it did not stop it.
    pub(super) fn helper_stops_due(&mut self, out: &mut Vec<Out>) {
        if self.helper_stops.is_empty() {
            return;
        }
        let now = self.now;
        let (due, waiting): (Vec<_>, Vec<_>) = std::mem::take(&mut self.helper_stops).into_iter().partition(|(_, by)| now >= *by);
        self.helper_stops = waiting;
        for (helper, _) in due {
            let Some(row) = self.chat.roster.agents().iter().find(|row| row.id == helper && row.stopping && !row.status.is_over()) else { continue };
            // What the helper is called: what it is for, else its kind, else its session's name.
            let name = [&row.description, &row.agent, &helper].into_iter().map(|words| words.trim()).find(|words| !words.is_empty()).map(|words| crate::graphemes::head(words, 80).to_string());
            let name = name.unwrap_or_default();
            // An Air task's request is held until it is answered, and an agent that never answers would leave the next press nothing to ask with: the answer that comes late is left out (`answered`).
            self.air_stop_calls.retain(|(_, held)| *held != helper);
            if self.chat.roster.stopping(&helper, false) {
                let items = self.chat.roster.agents().to_vec();
                self.window(out, chat::Event::Subagents { items });
            }
            let who = if self.who.trim().is_empty() { tr!("The agent").to_string() } else { self.who.trim().to_string() };
            self.agent_note(tr_f!("{who} did not stop {name}", who = who, name = name), true, out);
        }
    }
}
