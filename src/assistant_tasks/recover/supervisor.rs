//! A provider can reuse a conversation after the assistant closes its binding.
//! Only the original conversation may supervise a recovered worker.

use crate::assistant_tasks::record::Operation;
use crate::assistants::{agent::Part, binding::Binding, id::AssistantId};

/// The caller supplies the sole active holder from the current snapshot.
pub(crate) fn supervised_by(task: &Operation, owner: &AssistantId, binding: &Binding) -> bool {
    let caller = &task.caller;
    &task.owner == owner
        && caller.binding.as_ref() == Some(&binding.id)
        && binding.is_active()
        && binding.part == Part::Talks
        && binding.project == task.project
        && binding.conversation.as_deref() == Some(caller.thread.as_str())
        && binding.who.host == caller.host
        && binding.who.agent == caller.agent
        && binding.who.account == task.account
}

impl Operation {
    /// A replayed card is informational. Approval and answer controls
    /// stay with the original worker and its current request.
    pub(crate) fn pending_questions(&self, now: u64) -> impl Iterator<Item = (String, String)> + '_ {
        use crate::assistant_tasks::{phase::Phase, record::{AskKind, AskState}};
        self.asks.iter().filter(move |ask| {
            self.phase == Phase::NeedsAnswer && self.stopping.is_none() && ask.kind == AskKind::Question
                && ask.state == AskState::Open && ask.until.is_none_or(|until| until > now)
                && self.live_ask(&ask.request) == Some(*ask)
        }).map(|ask| (format!("{}-q{}", self.id.report_key(self.round), ask.seq), crate::report::redact(&ask.text)))
    }
}

/// History may outlive either agent. A saved report still belongs to
/// the old worker even when a new one has the same conversation id.
pub(crate) fn current_agents(task: &Operation, owner: &crate::assistants::record::Assistant) -> bool {
    owner.id == task.owner && owner.is_active() && owner.host == task.host && task.host == task.caller.host
        && owner.talks.agent == task.caller.agent && owner.seat_for(Part::Works).agent == task.executor.agent
        && task.digest == task.basis().digest()
}
