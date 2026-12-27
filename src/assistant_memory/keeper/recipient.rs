use super::{Assistant, ProjectId, Snapshot};

/// An unreadable row may be the missing owner or a competing claim.
/// Use the same recovery boundary as opening a conversation.
pub(super) fn directory_fault(assistants: &Snapshot) -> Option<crate::assistants::Fault> {
    if crate::assistants::opening::readable(assistants) {
        return None;
    }
    Some(assistants.found().forbids_writing().unwrap_or_else(|| {
        crate::assistants::Fault::Unreadable("assistant records are temporarily unavailable".into())
    }))
}

/// A bound Thread keeps its attribution even if another assistant is
/// archived. Only an unclaimed Thread can use the sole Project default.
/// The destination account in Ask cannot identify the source provider.
pub(super) fn resolve<'a>(
    assistants: &'a Snapshot,
    own: &[&'a Assistant],
    project: &ProjectId,
    thread: Option<&str>,
) -> Option<(&'a Assistant, bool)> {
    if let Some(thread) = thread {
        if !crate::assistants::binding::valid_session(thread) {
            return None;
        }
        let mut recipient: Option<&Assistant> = None;
        for assistant in assistants.all() {
            for binding in &assistant.bindings {
                if binding.conversation.as_deref() != Some(thread) {
                    continue;
                }
                // An ended binding still claims the id and vetoes fallback.
                if !binding.is_active() || &binding.project != project || !own.iter().any(|one| one.id == assistant.id)
                    || recipient.is_some_and(|one| one.id != assistant.id)
                {
                    return None;
                }
                recipient = Some(assistant);
            }
        }
        if let Some(owner) = recipient {
            return Some((owner, true));
        }
    }
    match own {
        [only] => Some((*only, false)),
        _ => None,
    }
}
