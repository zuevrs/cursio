//! A saved result needs its position among all messages the Thread will match on replay.
use std::collections::VecDeque;

#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct Position {
    pub row: usize,
    pub nth: usize,
    pub occurrence: usize,
    pub anchor: u64,
}

/// Count from the beginning even though the results are shown newest first.
pub(super) fn newest(rows: impl Iterator<Item = (usize, u64, bool)>, limit: usize) -> Vec<Position> {
    let mut counts = std::collections::HashMap::new();
    let mut last = VecDeque::new();
    for (nth, (row, anchor, wanted)) in rows.enumerate() {
        let count = counts.entry(anchor).or_insert(0);
        if wanted && limit > 0 {
            if last.len() == limit {
                last.pop_front();
            }
            last.push_back(Position { row, nth, occurrence: *count, anchor });
        }
        *count += 1;
    }
    last.into_iter().rev().collect()
}

pub(super) fn charge(remaining: &mut u64, size: u64, limit: u64) -> bool {
    if size == 0 || size > limit || size > *remaining {
        return false;
    }
    *remaining -= size;
    true
}

/// A query can be edited away and then typed again while its first read is still returning.
pub(crate) fn same_read<T>(shown: &std::sync::Arc<T>, sent: &std::sync::Arc<T>) -> bool {
    std::sync::Arc::ptr_eq(shown, sent)
}

pub(super) fn match_at(folded: &str, words: &[String]) -> Option<usize> {
    let (first, rest) = words.split_first()?;
    let at = folded.find(first)?;
    rest.iter().all(|word| folded.contains(word)).then_some(at)
}

// Both sources have their own limit. Appending keeps live targets stable as disk results arrive.
pub(crate) fn combined<T: Clone>(live: Vec<T>, saved: &[T]) -> impl Iterator<Item = T> {
    live.into_iter().chain(saved.iter().cloned())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_full_live_batch_still_leaves_saved_targets_reachable() {
        let live: Vec<_> = (0..24).collect();
        assert_eq!(combined(live.clone(), &[]).collect::<Vec<_>>(), live);
        let all: Vec<_> = combined(live.clone(), &[30, 31]).collect();
        assert_eq!(&all[..live.len()], live.as_slice());
        assert_eq!(&all[live.len()..], &[30, 31]);
    }

    #[test]
    fn both_terms_must_belong_to_the_same_cyrillic_message() {
        let terms = ["маяк".into(), "север".into()];
        let body = format!("{}север маяк", "я ".repeat(11_900));
        assert_eq!(match_at(&body, &terms), body.rfind("маяк"));
        assert_eq!(match_at("маяк", &terms), None);
        assert_eq!(match_at("север", &terms), None);
    }

    #[test]
    fn typing_the_same_words_again_does_not_accept_the_cancelled_read() {
        let first = std::sync::Arc::new(vec![String::from("rose")]);
        let shown = std::sync::Arc::new((*first).clone());
        assert!(!same_read(&shown, &first));
        assert!(same_read(&shown, &shown.clone()));
    }

    #[test]
    fn oversized_or_missing_data_cannot_exhaust_the_next_thread() {
        let mut bytes = 9;
        for size in [0, 10, u64::MAX] {
            assert!(!charge(&mut bytes, size, 8));
        }
        assert!(charge(&mut bytes, 8, 8));
        assert!(!charge(&mut bytes, 2, 8));
        assert!(charge(&mut bytes, 1, 8));
        assert!(!charge(&mut bytes, 1, 8));
    }

    #[test]
    fn skipping_an_earlier_match_does_not_move_the_jump() {
        let rows = [(0, 7, false), (2, 8, true), (5, 7, true), (9, 7, true)];
        let hits = newest(rows.into_iter(), 2);
        assert_eq!(hits[0], Position { row: 9, nth: 3, occurrence: 2, anchor: 7 });
        assert_eq!(hits[1], Position { row: 5, nth: 2, occurrence: 1, anchor: 7 });
        assert!(newest(rows.into_iter(), 0).is_empty());
        assert!(newest(std::iter::empty(), 24).is_empty());
    }
}
