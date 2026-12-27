//! Read only the scoped, replacement-filtered Home snapshot. The Tasks tab
//! keeps its usual order. A quiet worker may still be running.
use super::{Go, Item, Stand};

pub(crate) fn quiet(item: &Item, now: u64, occupied: bool) -> bool {
    !occupied && item.stand == Stand::Working && item.at != 0 && now.saturating_sub(item.at) >= 5 * 86_400
}

/// Preserve Home's open requests (including the memory sheet), then fill
/// from both pages before falling back to ordinary progress. A task can
/// appear in several feeds, but its destination is independent of its title.
pub(crate) fn suggestions<'a>(
    home: Vec<&'a Item>,
    tasks: impl Iterator<Item = &'a Item>,
    quiet_tasks: &std::collections::HashSet<String>,
    limit: usize,
) -> Vec<&'a Item> {
    // Defer the history scan until open requests leave a free slot.
    let candidates = std::iter::once_with(|| {
        let mut candidates = tasks.filter(|item| {
            matches!(item.stand, Stand::Blocked | Stand::Failed) || quiet_tasks.contains(&item.key)
        }).collect::<Vec<_>>();
        candidates.sort_by_key(|item| (item.stand == Stand::Working, std::cmp::Reverse(item.at), &item.key));
        candidates
    }).flatten();

    let mut seen = std::collections::HashSet::new();
    home.iter().copied().filter(|item| item.stand.asks_you())
        .chain(candidates)
        .chain(home.iter().copied().filter(|item| !item.stand.asks_you()))
        .filter(|item| match &item.go {
            Go::Decisions => true,
            Go::Task(key) => !key.trim().is_empty() && key == &item.key && seen.insert(key),
            _ => false,
        })
        .take(limit)
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::assistant_space::Need;

    fn row(key: &str, stand: Stand, at: u64) -> Item {
        Item {
            title: "Shared title".into(),
            key: key.into(),
            caller: Some(format!("thread-{key}")),
            executor: String::new(),
            go: Go::Task(key.into()),
            stand,
            at,
        }
    }

    #[test]
    fn refill_across_threads_by_destination_and_recover_on_refresh() {
        let question = row("q", Stand::NeedsYou(Need::Answer), 11);
        let progress = row("p", Stand::Working, 900);
        let idle = row("i", Stand::Working, 32);
        let mut failure = row("f", Stand::Failed, 67);
        let blocked = row("b", Stand::Blocked, 53);
        let mut invalid = row("x", Stand::Failed, 89);
        invalid.go = Go::Task(question.key.clone());
        let quiet_tasks = [idle.key.clone()].into_iter().collect();
        let home = vec![&question, &progress, &question];
        for _ in 0..2 {
            let history = [&invalid, &idle, &blocked, &failure, &failure];
            let rows = suggestions(home.clone(), history.into_iter(), &quiet_tasks, 4);
            assert_eq!(rows, [&question, &failure, &blocked, &idle]);
            assert_eq!(suggestions(home.clone(), history.into_iter(), &quiet_tasks, 1), [&question]);
        }
        failure.stand = Stand::Done;
        assert_eq!(suggestions(home, [&failure, &blocked].into_iter(), &quiet_tasks, 3), [&question, &blocked, &progress]);
    }

    #[test]
    fn inactivity_never_overrides_a_worker_or_an_invalid_clock() {
        let item = row("work", Stand::Working, 113);
        let threshold = item.at + 5 * 86_400;
        assert!(quiet(&item, threshold, false));
        assert!(!quiet(&item, threshold - 1, false));
        assert!(!quiet(&item, threshold, true));
        assert!(!quiet(&item, 0, false));
        assert!(!quiet(&row("unknown", Stand::Working, 0), threshold, false));
        assert!(!quiet(&row("finished", Stand::Done, 1), threshold, false));
    }
}
