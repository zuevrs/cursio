use super::*;

/// Indices belong to one immutable rendering. Never replay them on a new list.
#[derive(Default)]
pub(super) struct Batch {
    checked: std::collections::BTreeSet<usize>,
    pub(super) confirming: bool,
    pub(super) retiring: bool,
}

impl Batch {
    pub(super) fn contains(&self, index: usize) -> bool {
        self.checked.contains(&index)
    }

    pub(super) fn indices(&self) -> impl Iterator<Item = usize> + '_ {
        self.checked.iter().copied()
    }

    pub(super) fn count(&self) -> usize {
        self.checked.len()
    }

    pub(super) fn toggle(&mut self, rows: &[Candidate], index: usize) {
        if !self.confirming && rows.get(index).is_some_and(|row| row.due)
            && !self.checked.remove(&index)
        {
            self.checked.insert(index);
        }
    }

    pub(super) fn submit(&self, rows: &[Candidate], book: &Book, at: &Anchor, prefs: &Preferences,
                         path: &Path, now: u64) -> Result<(), ()> {
        if self.retiring || !self.confirming || self.checked.is_empty() {
            return Err(());
        }
        let current = candidates(book, at, prefs, now);
        let by_id: std::collections::HashMap<_, _> = current.iter()
            .map(|row| (row.note.id.as_str(), row))
            .collect();
        let mut next = prefs.clone();
        for &index in &self.checked {
            let shown = rows.get(index).filter(|row| row.due).ok_or(())?;
            let fresh = by_id.get(shown.note.id.as_str()).ok_or(())?;
            if !fresh.due || fresh.note != shown.note || fresh.peer != shown.peer || fresh.aged != shown.aged {
                return Err(());
            }
            let one = &fresh.note;
            next.kept.insert(receipt(one), (one.made, now.max(one.changed).max(one.made)));
        }
        next.scans.remove(at.project().as_str());
        prefs.replace(path, &next)
    }
}
