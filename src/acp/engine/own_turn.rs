//! A turn that the agent begins by itself.
//!
//! OpenCode 2 hands the report of a helper that ended in the background to the main agent as a message of its own, and the agent answers it as a turn: its words and
//! calls come with no prompt open, nothing says that the turn began, and nothing says that it ended (seen with 2.4.4: a command that was declined while a helper ran in the background, and the helper's report). The
//! Thread showed them as rows with no Working and no Stop, the rail never heard that the agent was at work, and a message said meanwhile was refused by the agent
//! (`-32603 Session already has an active ACP prompt`), which came out as a red card. Claude Code's adapter does the same once the client names `backgroundSubagents`: it answers the prompt at the
//! turn's result while a helper goes on in the background, and the words that the model says when the helper has ended come with no prompt open (an autonomous cycle).
//!
//! For an agent whose card says that it does this (`VendorAcpQuirks::starts_own_turns`) the first word, thought, plan or call that comes when no turn is open is taken for the
//! beginning of one. The turn is the Thread's own in every other way: Working with its Stop, the footer, the rail, and a message said meanwhile waits in the queue (or is taken
//! into the turn by the agent's own steering, which is what Send now does). Only its end has to be guessed, for nothing says it: the agent has said nothing for `QUIET`
//! with no call of it open and nothing asked of the person, or for `AFTER_USAGE` after the `usage_update` that it says when it has finished, or `AFTER_STOP` after a
//! Stop at the most. A message that the agent refuses in the moment before its first word is sent again until the turn is over (`retry::ACTIVE_PROMPT_TRIES`).

use super::*;

/// How long the agent must say nothing, with no call of its open and nothing asked of the person, for the turn to be over. A model may think for some seconds between
/// two of its steps (the recorded turns have gaps of up to 5 s), so it is longer than that.
pub(super) const QUIET: Duration = Duration::from_secs(12);

/// The same after a `usage_update`, which the agent says when it has finished what it was doing.
pub(super) const AFTER_USAGE: Duration = Duration::from_millis(1500);

/// How long the agent must say nothing, after a Stop, for the turn to be called stopped: what it still says as it winds up is not cut off.
pub(super) const AFTER_STOP_QUIET: Duration = Duration::from_millis(1500);

/// The longest a Stop waits for the agent to be quiet.
pub(super) const AFTER_STOP: Duration = Duration::from_secs(6);

/// A turn that has a call that never ends, or a question that nobody answers, is not waited for for ever.
pub(super) const LONGEST_SILENCE: Duration = Duration::from_secs(600);

/// What is known of a turn that the agent began by itself.
#[derive(Clone, Copy, Debug)]
pub(super) struct Own {
    /// When the agent last said or did anything of it.
    last: Duration,
    /// When the agent said `usage_update`, if it has not said anything since.
    usage: Option<Duration>,
}

/// Whether this is the agent saying or doing something of its own accord: a word, a thought, a plan, or a call that begins.
fn begins(update: &Value) -> bool {
    matches!(text(update, "sessionUpdate"), Some("agent_message_chunk" | "agent_thought_chunk" | "plan" | "tool_call"))
}

/// Whether this is the agent at work: what begins a turn, and the going on of a call.
fn works(update: &Value) -> bool {
    begins(update) || text(update, "sessionUpdate") == Some("tool_call_update")
}

impl Engine {
    /// What the agent says of the session itself came (a helper's own frames are left out, for the helper is at work and the main agent may not be: OpenCode marks them with the helper's
    /// session, Claude Code's adapter with the call that began the helper). With no turn open, a word or a call begins one; with one of the agent's own open, anything of it keeps it open.
    pub(super) fn own_turn_work(&mut self, update: &Value, out: &mut Vec<Out>) {
        if !self.starts_own_turns || !works(update) || child::helper_session_of(update).is_some() || child::is_claude_helper_step(update) {
            return;
        }
        if let (Phase::Turn(_), Some(own)) = (self.phase, self.own.as_mut()) {
            own.last = self.now;
            own.usage = None;
            return;
        }
        if self.phase == Phase::Idle && begins(update) && self.own_turn_may_begin() {
            self.own_turn_begins(out);
        }
    }

    /// The agent said `usage_update`: what it was doing is done, unless it says more.
    pub(super) fn own_turn_usage(&mut self) {
        if let Some(own) = self.own.as_mut() {
            own.usage = Some(self.now);
        }
    }

    /// Whether a turn that the agent begins now is one that the Thread takes for work: it is no history that is told again, no session that is being gone to, and no
    /// compaction or wait for room is on.
    fn own_turn_may_begin(&self) -> bool {
        self.session.is_some()
            && self.chat.on
            && !self.opts.omp_rpc
            && !self.is_replaying()
            && self.swap.is_none()
            && self.compaction_shown == compaction::Shown::Nothing
            && self.self_compacting.is_none()
            && !self.waits_for_room()
    }

    /// The turn begins, as the Thread's own do, less what a message of the person's goes with: no row for it, no snapshot of the files, no prompt to be sent again.
    fn own_turn_begins(&mut self, out: &mut Vec<Out>) {
        // The place that a turn holds under the limit on how many Threads work at once (`room.rs`) is taken if there is one: this turn is at work already and is no turn to refuse.
        let _ = self.takes_a_place();
        let id = self.next_id();
        self.enter(Phase::Turn(id));
        self.own = Some(Own { last: self.now, usage: None });
        self.turn_began = self.now;
        self.again.finish();
        // What waits in the queue is told as waiting, and `Started` would take the first of it out: it is told as work only.
        if self.queue.is_empty() {
            self.window(out, chat::Event::Started);
        } else {
            self.window_works(out, None);
        }
        self.cancelling = None;
        self.stop_left_command = false;
        self.cancel_said = false;
        self.omp_unsettled = false;
        self.hurry = turns::Hurry::default();
        self.thought_of = false;
        self.doing = None;
        self.steered.clear();
        self.agent_turn_id = None;
        self.pending_steers.clear();
        self.compacting = false;
        self.transcript.began_turn();
        self.plan_hold.begin();
        self.tell(Told { state: Some(AgentState::Working), ..Told::default() }, out);
    }

    /// Time passes: a turn of the agent's own is over when it has been quiet, or a little after a Stop.
    pub(super) fn own_turn_tick(&mut self, out: &mut Vec<Out>) {
        let Some(own) = self.own else {
            return;
        };
        if !matches!(self.phase, Phase::Turn(_)) {
            self.own = None;
            return;
        }
        let silent = self.now.saturating_sub(own.last);
        let waits = !self.asks.is_empty() || self.transcript.calls_open();
        let over = if let Some(stopped) = self.cancelling {
            silent >= AFTER_STOP_QUIET || self.now.saturating_sub(stopped) >= AFTER_STOP
        } else if let Some(usage) = own.usage {
            self.now.saturating_sub(usage) >= AFTER_USAGE
        } else if waits {
            silent >= LONGEST_SILENCE
        } else {
            silent >= QUIET
        };
        if over {
            let reason = if self.cancelling.is_some() { "cancelled" } else { "end_turn" };
            self.own = None;
            self.turn_ended(Ok(json!({"stopReason": reason})), out);
        }
    }

    /// Whether the Thread is in a turn that the agent began by itself, for the tests.
    #[cfg(test)]
    pub(crate) fn in_own_turn(&self) -> bool {
        self.own.is_some()
    }
}
