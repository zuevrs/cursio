use super::*;
use crate::assistant_memory::{Fault, record::State};

pub(super) fn retired(book: &Book, at: &Anchor) -> Vec<Decision> {
    book.of(at.assistant(), at.project()).filter(|one| one.state == State::Retired).cloned().collect()
}

/// Called only inside Memory::change. Validate the entire preview before
/// touching a row. A failed write discards the working book, including undo.
pub(super) fn apply(batch: &batch::Batch, rows: &[Candidate], book: &mut Book, at: &Anchor,
                    prefs: &Preferences, now: u64) -> Result<(), Fault> {
    let stale = || Fault::Stale { revision: book.revision() };
    if !batch.confirming || !batch.retiring || batch.count() == 0 || book.has_unread_rows() || book.revision() >= u64::MAX - 1 {
        return Err(stale());
    }
    if conflict(batch, rows) {
        return Err(stale());
    }
    let fresh = classify(book.of(at.assistant(), at.project()).collect(), at, prefs, now, true);
    let mut selected = Vec::new();
    for index in batch.indices() {
        let shown = rows.get(index).filter(|row| row.due).ok_or_else(stale)?;
        let current = fresh.iter().find(|row| row.note.id == shown.note.id).ok_or_else(stale)?;
        if !current.due || current.note != shown.note || current.aged != shown.aged || current.peer != shown.peer
            || !flaggable(&current.note) || current.note.revision >= u64::MAX - 2
        {
            return Err(stale());
        }
        // A punctuation match is only a hint. Preserve the exact comparison
        // copy the person saw, even when it also qualifies by age.
        if let Some((key, _)) = &shown.peer {
            let survivor = rows.iter().find(|row| receipt(&row.note) == *key).ok_or_else(stale)?;
            if !verify(book, at, &survivor.note) || survivor.note.reach != shown.note.reach {
                return Err(stale());
            }
        }
        selected.push(&shown.note);
    }
    for one in selected {
        book.set_retired(at, one, true, now)?;
    }
    Ok(())
}

pub(super) fn restore(book: &mut Book, at: &Anchor, shown: &Decision, confirmed: bool, now: u64) -> Result<(), Fault> {
    if !confirmed || shown.state != State::Retired || !flaggable(shown) || book.has_unread_rows() || book.revision() >= u64::MAX - 1
        || shown.source.clone().map(words::clean_source).transpose()? != shown.source
        || words::clean(&shown.text)? != shown.text || words::clean_reach(shown.reach.clone())? != shown.reach
    {
        return Err(Fault::Stale { revision: shown.revision });
    }
    book.set_retired(at, shown, false, now)
}

pub(super) fn conflict(batch: &batch::Batch, rows: &[Candidate]) -> bool {
    let checked: std::collections::HashSet<_> = batch.indices()
        .filter_map(|i| rows.get(i)).map(|row| receipt(&row.note)).collect();
    batch.indices().any(|i| rows.get(i).and_then(|row| row.peer.as_ref())
        .is_some_and(|(key, _)| checked.contains(key)))
}
