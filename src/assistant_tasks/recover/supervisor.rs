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
