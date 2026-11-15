//! A Stop that an agent says while a helper of its own is still at work (b226: MonoCode, Synara and T3 Code mended the same; T3 Code's
//! issue 15099).
//!
//! Claude Code, Cursor Agent, Grok and the extensions that omp, pi and OpenCode run say `Stop` when the agent has done answering. A helper
//! that the agent started to run alongside (a subagent in the background) may still work then, and when it ends the agent is woken for what it
//! found. The pane was Done for that spell and every window said `Finished` to the person for it, which was not true: the work was not over.
//!
//! The word is KEPT instead (`PaneInner::done_held`). The pane stays as it was, and when the last helper that the agent told of ends, the word
//! is applied as it was said, once, so the person is told when the work is over and not before. What the agent says for itself after the Stop
//! (a new prompt, a tool call of its own, the hand-back of a helper's report) ends the keeping: the Stop is no longer what it says.
//!
//! What is NOT kept, because holding it would keep a pane at work for good or change what a Manager is for:
//! - a failure or a question (only `Done` is the end of a turn that is kept);
//! - the words that Cursio itself makes of the screen (an agent that was interrupted says no Stop: `check_stop_watch`), which do not come
//!   through `apply_told`;
//! - a Thread: its turn ends by what the agent's protocol says and the engine says it in the same words, and a helper whose end is never told
//!   would keep the Thread at work for good;
//! - the panes that the agent began (`pane-N` notes, which are the server's own word and not an agent's): a Manager that ends its turn while its
//!   helpers work in panes is Done, and the reports of those helpers are typed into it when it is idle, which is how it is woken.

use super::*;

/// Whether a helper's id is the server's own note of a pane that the agent began (`pane-N`, see `propagate_to_parent_with` and `close_one`).
fn is_pane_note(id: &str) -> bool {
    id.strip_prefix("pane-").is_some_and(|number| !number.is_empty() && number.bytes().all(|byte| byte.is_ascii_digit()))
}

/// Whether the agent told of a helper of its own that has not ended, in the status that the pane has.
fn helper_at_work(status: Option<&PaneStatus>) -> bool {
    status.is_some_and(|status| status.subagents.iter().any(|sub| !sub.done && !is_pane_note(&sub.id)))
}

impl Server {
    /// What an agent told, by a hook or in what it printed (`set_status`, `hear_report`). Its Stop is kept while a helper of its own is at work;
    /// every other word is applied as it was.
    pub(super) fn apply_told(&self, pane: &Pane, inner: &mut PaneInner, said: Said) {
        let ends_turn = said.state == Some(AgentState::Done) && said.task.is_none() && said.subagent.is_none();
        if ends_turn && pane.chat.is_none() && helper_at_work(inner.status.as_ref()) {
            inner.done_held = Some(said);
            return;
        }
        // The end of a turn is kept for the plugins that check turns, where there are some (`server_turn_check`); every other word is said as it was.
        self.say_or_check(pane, inner, said);
    }

    /// A helper ended (`apply_helper`): the Stop that was kept for it is said now, when no helper of the agent's own is left at work.
    pub(super) fn release_held(&self, pane: &Pane, inner: &mut PaneInner) {
        if helper_at_work(inner.status.as_ref()) {
            return;
        }
        if let Some(said) = inner.done_held.take() {
            self.say_or_check(pane, inner, said);
        }
    }
}
