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

/// Both approval buttons must authorize the exact proposal that was displayed.
/// A well-formed link can still belong to another Project or a replaced account.
pub(in crate::workspace) fn accept_offer(book: &mut Book, at: &Anchor, one: &Decision,
                           snapshot: &crate::assistants::snapshot::Snapshot, now: u64) -> Result<(), crate::assistant_memory::Fault> {
    use crate::assistant_memory::{Fault, source};
    let stale = || Fault::Stale { revision: one.revision };
    if !readable(book) || !offered(one) || !flaggable(one) || book.get(&one.id) != Some(one)
        || &one.owner != at.assistant() || &one.project != at.project()
        || one.revision >= u64::MAX - 1 || book.revision() >= u64::MAX - 1
        || words::clean(&one.text)? != one.text || words::clean_reach(one.reach.clone())? != one.reach
        || one.source.clone().map(words::clean_source).transpose()? != one.source
    {
        return Err(stale());
    }
    if one.source.is_some() {
        if !linked(snapshot, one) {
            return Err(stale());
        }
    } else if source::fingerprints(one) != Ok(None) {
        return Err(stale());
    }
    book.accept(at, &one.id, one.revision, now)
}
