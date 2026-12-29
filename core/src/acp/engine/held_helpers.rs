//! Helpers that run apart from their turn and that nothing says the end of (`VendorAcpQuirks::holds_helpers_by_turn`: OpenCode 2).
//!
//! OpenCode 2 launches a helper with a call that is answered at once, its result saying the helper's own status (`running`), and hands the helper's report to the main agent later as a message of its own, which the
//! agent answers as a turn (`own_turn.rs`). No frame names the helper's end, so the roster is never told it. A helper settled with its launch is a card that says Done while the helper works, and one left at work for
//! ever is a wheel that turns for ever and an agent that is never let go. The turns are what there is to go by: a helper is at work through the turn that launched it and through the turn after it (the report's),
//! and is closed at the end of that one, as stopped and never as done, for nobody said that it ended. A turn that did not end well, a Stop, and the end of a replay close every such helper at once, except that a Stop of an agent whose
//! card says that it leaves its helpers at work (`stop_leaves_helpers`: dsh over ACP) closes none: the helpers and the calls that began them go on, with a note under the Stop that says so, and the end of the next turn that
//! goes well closes them.
//!
//! None of this is for dsh over its SDK (`on_sdk_bridge`), though the card is the same card: there the bridge tells each helper's end (`subagent.finished`), so no turn is a bound for a helper that is at work and the
//! helper's row stays at work as long as the server says it is, and a Stop ends the process and so every helper with it, which the bridge says before the turn is answered (`dsh_sdk::helpers::all_stopped`).

use super::*;

impl Engine {
    /// A turn ended (`fine` is whether it ended well) or the helpers' time is out some other way (a Stop with no turn at work, the end of a replay): the helpers that the roster says run apart and are at work are
    /// kept through the first end that they see and closed at the next, or at once where `fine` is false, and the Thread is told the roster when one was closed. Nothing is done for an agent whose card does not hold
    /// its helpers by turn. A command that the agent put in the background is no helper (`wakes_nobody`, `background.rs`) and is never closed here: the agent said that it goes on after a Stop and a turn's end, and what ends
    /// its row is its own word, the end that follows a Stop, a look at the processes or the end of the agent's program. Whether a helper was closed.
    pub(super) fn close_held_helpers(&mut self, fine: bool, out: &mut Vec<Out>) -> bool {
        if self.on_sdk_bridge() || !self.vendor().is_some_and(|card| card.acp_quirks.holds_helpers_by_turn()) {
            return false;
        }
        let at_work: Vec<String> = self.helpers_at_work().map(|sub| sub.id.clone()).collect();
        let due: Vec<String> = at_work.iter().filter(|id| !fine || self.held_apart.contains(id)).cloned().collect();
        self.held_apart = at_work.into_iter().filter(|id| !due.contains(id)).collect();
        if self.chat.roster.close_apart_of(&due).is_empty() {
            return false;
        }
        let items = self.chat.roster.agents().to_vec();
        self.window(out, chat::Event::Subagents { items });
        true
    }

    /// The rows of the helpers that run apart from their turns and are at work: not a command in the background (`wakes_nobody`), and not a row that is over.
    fn helpers_at_work(&self) -> impl Iterator<Item = &plan::Subagent> {
        self.chat.roster.agents().iter().filter(|sub| sub.detached && !sub.wakes_nobody && !sub.status.is_over())
    }

    /// Whether this agent's Stop ends its turn and leaves its helpers at work (`VendorAcpQuirks::stop_leaves_helpers`). Not over dsh's SDK, where a Stop ends the process and every helper with it.
    pub(super) fn stop_leaves_helpers(&self) -> bool {
        !self.on_sdk_bridge() && self.vendor().is_some_and(|card| card.acp_quirks.stop_leaves_helpers())
    }

    /// The calls that began the helpers that a Stop of this agent leaves at work: they go on with their helpers, and are not ended with the turn (`Transcript::cancel_all_but`, and the Thread's `ChatLog` says the same
    /// of a call whose helper the roster still says runs apart). None for an agent whose Stop ends its helpers.
    pub(super) fn calls_kept_through_a_stop(&self) -> Vec<String> {
        if !self.stop_leaves_helpers() {
            return Vec::new();
        }
        self.helpers_at_work().filter_map(|sub| sub.parent_call.clone()).collect()
    }

    /// The end of a turn by a Stop that the helpers of this agent are kept through (`stop_leaves_helpers`): none is closed, for the Stop did not end it. The ones that began in this turn are kept through it as through a turn that
    /// went well, and the ones that were kept through an earlier end stay so, so that the end of the next turn that goes well is the one that closes them, as stopped.
    pub(super) fn keep_helpers_through_a_stop(&mut self) {
        if !self.vendor().is_some_and(|card| card.acp_quirks.holds_helpers_by_turn()) {
            return;
        }
        self.held_apart = self.helpers_at_work().map(|sub| sub.id.clone()).collect();
    }

    /// The note under a Stop that left helpers at work, in the words of the card (`stop_leaves_helpers_note`), once, as the note about a command that goes on is said (`command_goes_on_note`). Nothing where no helper is at work
    /// or the card says nothing.
    pub(super) fn helpers_go_on_note(&mut self, out: &mut Vec<Out>) {
        // Not over dsh's SDK, where the helpers at work end with the Stop (`stop_leaves_helpers`).
        let count = self.helpers_at_work().count();
        if count == 0 || !self.stop_leaves_helpers() {
            return;
        }
        let Some(words) = self.vendor().and_then(|card| card.acp_quirks.stop_leaves_helpers_note(count)) else {
            return;
        };
        self.window(out, chat::Event::Note { text: words.clone(), bad: false });
        let shown = self.look.dim(&format!("  {words}"));
        self.line(out, Block::Tool, &shown);
    }

    /// The Manager was told that the agent was done for now with background work left, and a Stop closed that work: it is told the Done again with what is left, which is nothing for the helpers of an agent that
    /// holds them by turn, so that it does not wait for a report that will not come (as `omp_settle` does for omp).
    pub(super) fn retell_background(&mut self, out: &mut Vec<Out>) {
        let Some(told) = self.told.clone().filter(|told| told.state == Some(AgentState::Done) && told.background.is_some()) else {
            return;
        };
        let left = Some(self.background_tasks()).filter(|count| *count > 0);
        self.tell(Told { background: left, ..told }, out);
    }
}
