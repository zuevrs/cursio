use super::*;

pub(super) fn linked(snapshot: &crate::assistants::snapshot::Snapshot, one: &Decision) -> bool {
    use crate::assistant_memory::source::{self, Way};
    let Some(from) = &one.source else { return false };
    matches!(source::way(snapshot, one, ""), Way::Open { .. })
        && match source::fingerprints(one) {
            Ok(Some(_)) => from.task.is_none() && from.message.is_some(),
            Ok(None) => true,
            Err(_) => false,
        }
}

/// Recheck the displayed row before opening confirmation and again under
/// the write lock. A reused revision alone cannot identify the source.
pub(super) fn current_offer(book: &Book, at: &Anchor, one: &Decision) -> bool {
    readable(book) && offered(one) && &one.owner == at.assistant() && &one.project == at.project()
        && book.get(&one.id) == Some(one) && one.revision < u64::MAX - 1 && book.revision() < u64::MAX - 1
}

pub(super) fn available_origin(snapshot: &crate::assistants::snapshot::Snapshot, one: &Decision) -> bool {
    if one.source.is_some() {
        linked(snapshot, one)
    } else {
        crate::assistant_memory::source::fingerprints(one) == Ok(None)
    }
}

/// Both approval buttons must authorize the exact proposal that was displayed.
/// A well-formed link can still belong to another Project or a replaced account.
pub(in crate::workspace) fn accept_offer(book: &mut Book, at: &Anchor, one: &Decision,
                           snapshot: &crate::assistants::snapshot::Snapshot, now: u64) -> Result<(), crate::assistant_memory::Fault> {
    use crate::assistant_memory::Fault;
    let stale = || Fault::Stale { revision: one.revision };
    if !current_offer(book, at, one) || !flaggable(one) || !available_origin(snapshot, one)
        || words::clean(&one.text)? != one.text || words::clean_reach(one.reach.clone())? != one.reach
        || one.source.clone().map(words::clean_source).transpose()? != one.source
    {
        return Err(stale());
    }
    book.accept(at, &one.id, one.revision, now)
}
