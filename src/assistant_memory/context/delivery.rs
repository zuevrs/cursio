//! Allocate whole notes before checking receipts. Otherwise resuming the same
//! conversation would page through the entire archive beyond its budget.

#[derive(Default)]
pub(super) struct Delivery {
    pub selected: Vec<usize>,
    pub already: usize,
    pub left_out: usize,
}

pub(super) struct Candidate<'a, Id> {
    pub index: usize,
    pub text: &'a str,
    pub required: bool,
    pub current: bool,
    pub related: bool,
    pub recent: u64,
    pub changed: u64,
    pub made: u64,
    pub id: &'a Id,
    pub sent: bool,
}

/// Review reminders are advisory. A due rule still outranks every optional
/// note. A due sibling note loses its boost until the person confirms it.
pub(super) fn choose<Id: Ord>(mut rows: Vec<Candidate<'_, Id>>, limit: usize, remaining: usize) -> Delivery {
    use std::cmp::Reverse;
    rows.sort_by_key(|row| {
        let sibling = !row.required && row.current && row.related;
        let activity = if row.required { row.changed } else { row.recent };
        (Reverse((row.required, sibling, activity, row.changed, row.made)), row.id)
    });
    // Imported duplicates can bypass the editor. Keep the winning source
    // and count a matching receipt even if the preferred source changes.
    let mut seen = std::collections::HashSet::new();
    let sent: std::collections::HashSet<_> = rows.iter().filter(|row| row.sent).map(|row| (row.text, row.required)).collect();
    rows.retain(|row| seen.insert(row.text));
    let costs = rows.iter().map(|row| (cost(row.text), sent.contains(&(row.text, row.required))));
    let mut batch = select(costs, limit, remaining);
    for index in &mut batch.selected {
        *index = rows[*index].index;
    }
    batch
}

pub(super) fn select(rows: impl Iterator<Item = (usize, bool)>, limit: usize, mut remaining: usize) -> Delivery {
    let mut batch = Delivery::default();
    for (index, (cost, sent)) in rows.enumerate() {
        if batch.selected.len() + batch.already >= limit || cost > remaining {
            batch.left_out += 1;
            continue;
        }
        remaining -= cost;
        if sent {
            batch.already += 1;
        } else {
            batch.selected.push(index);
        }
    }
    batch
}

/// Count indentation and the list marker too. A continuation cannot start another item.
pub(super) fn cost(text: &str) -> usize {
    text.lines().map(|line| 3 + line.chars().count()).sum()
}

/// A receipt can arrive after the person edited or removed the note.
/// Missing and superseded revisions cannot acknowledge the replacement.
pub(super) fn pending(sent: u64, current: Option<u64>, recorded: bool) -> bool {
    current == Some(sent) && !recorded
}

/// Tasks carry their own key. A conversation may not substitute a different
/// key when the receipt is stored, even when both belong to the same person.
pub(super) fn receipt_key<'a>(binding: Option<&'a str>, key: &'a str) -> Option<&'a str> {
    match binding {
        Some(id) if id != key => None,
        _ if key.trim().is_empty() => None,
        _ => Some(key),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_a_matching_destination_can_commit_a_receipt() {
        assert_eq!(receipt_key(Some("a"), "b"), None);
        assert_eq!(receipt_key(Some("a"), ""), None);
        assert_eq!(receipt_key(None, "   "), None);
        assert_eq!(receipt_key(Some("a"), "a"), Some("a"));
        assert_eq!(receipt_key(None, "task"), Some("task"));
    }

    #[test]
    fn late_and_repeated_receipts_leave_only_live_undelivered_revisions() {
        let revisions = [Some(1), Some(2), None, Some(1)];
        let mut recorded = [false; 4];
        for index in [0, 0, 1, 2] {
            if pending(1, revisions[index], recorded[index]) {
                recorded[index] = true;
            }
        }
        let retry = select(revisions.into_iter().zip(recorded).filter_map(|(revision, sent)| revision.map(|_| (1, sent))), 4, 4);
        assert_eq!((retry.already, retry.selected), (1, vec![1, 2]));
        assert!(!pending(2, Some(2), true));
        assert!(pending(2, Some(2), false));
    }

    #[test]
    fn a_partial_send_retries_only_the_missing_part_of_the_same_budget() {
        let sizes = [4, 9, 3, 2];
        let resume = |marks: &[usize]| select(sizes.iter().enumerate().map(|(i, size)| (*size, marks.contains(&i))), 2, 8);
        let first = resume(&[]);
        assert_eq!(first.selected, [0, 2]);
        assert_eq!(resume(&[]).selected, first.selected);
        let retry = resume(&[0]);
        assert_eq!((retry.selected, retry.already, retry.left_out), (vec![2], 1, 2));
        let done = resume(&[0, 2]);
        assert_eq!((done.selected.len(), done.already, done.left_out), (0, 2, 2));
    }

    #[test]
    fn multiline_cost_is_paid_in_full_or_skipped() {
        let size = cost("α\n\nβ");
        assert_eq!(size, 11);
        assert!(select([(size, false)].into_iter(), 1, size - 1).selected.is_empty());
        assert_eq!(select([(size, false)].into_iter(), 1, size).selected, [0]);
    }
}

#[cfg(test)]
mod priority_tests {
    use super::*;

    #[test]
    fn changing_the_winning_source_does_not_repeat_an_imported_duplicate() {
        let notes = ["a\nb", "a\nb", "A\nb", "c"];
        let budget = cost(notes[0]) + cost(notes[2]);
        let select_batch = |sent: Option<usize>, current: bool| {
            let rows = notes.iter().enumerate().map(|(index, text)| Candidate {
                index, text, required: index == 2, related: index == 0, current,
                recent: index as u64, changed: index as u64, made: index as u64,
                id: &notes[index], sent: sent == Some(index),
            }).collect();
            choose(rows, notes.len(), budget)
        };
        let first = select_batch(None, true);
        assert_eq!(first.selected, [2, 0]);
        assert_eq!(first.left_out, 1);
        let retry = select_batch(Some(1), true);
        assert_eq!((retry.selected, retry.already, retry.left_out), (vec![2], 1, 1));
        assert_eq!(select_batch(None, false).selected, [2, 3]);
    }
}
