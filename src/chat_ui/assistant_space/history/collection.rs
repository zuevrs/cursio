//! Keep ownership separate from display position. An empty binding is the local
//! unnamed Thread and must never collect workers whose caller is missing.
/// Session metadata sometimes falls back to an absolute working directory.
pub(super) fn metadata(raw: &str) -> Option<&str> {
    let value = raw.trim();
    if value.is_empty() || value.starts_with(['/', '\\']) || value.starts_with("~/")
        || value.starts_with("file:") || value.as_bytes().get(1..3) == Some(b":/")
        || value.as_bytes().get(1..3) == Some(b":\\") {
        return None;
    }
    Some(value)
}

pub(super) fn groups<'a>(
    chats: impl Iterator<Item = (usize, &'a str, bool, Option<u64>)>,
    activity: impl Iterator<Item = (&'a str, u64)>,
    oldest: bool,
    pin_current: bool,
) -> Vec<usize> {
    let mut latest = std::collections::HashMap::new();
    for (binding, at) in activity.filter(|(binding, _)| !binding.is_empty()) {
        let stamp = latest.entry(binding).or_insert(at);
        *stamp = (*stamp).max(at);
    }
    let mut seen = std::collections::HashSet::new();
    let mut rows = Vec::new();
    let mut chats: Vec<_> = chats.collect();
    let home = chats.iter().position(|row| row.2);
    if let Some(at) = home {
        chats[..=at].rotate_right(1);
    }
    for (index, binding, here, at) in chats {
        if (here || !binding.is_empty()) && seen.insert(binding) {
            rows.push((index, at.max(latest.get(binding).copied())));
        }
    }
    let pinned = usize::from(pin_current && home.is_some());
    rows[pinned..].sort_by(|a, b| match (a.1, b.1) {
        (Some(left), Some(right)) if oldest => left.cmp(&right),
        _ => b.1.cmp(&a.1),
    });
    rows.into_iter().map(|(index, _)| index).collect()
}

/// Keep the source index and exact destination together across late arrivals.
/// Only the current row may claim an unbound local message.
pub(super) fn destinations<'a>(
    order: impl Iterator<Item = (usize, &'a str, bool)>,
    hits: impl Iterator<Item = &'a str>,
) -> Vec<(usize, usize)> {
    let mut allowed = std::collections::HashMap::new();
    for (rank, (index, binding, here)) in order.enumerate() {
        if here || !binding.is_empty() {
            allowed.entry(binding).or_insert((rank, index));
        }
    }
    let mut rows = hits.enumerate().filter_map(|(source, binding)| {
        allowed.get(binding).map(|&(rank, index)| (rank, source, index))
    }).collect::<Vec<_>>();
    rows.sort_by_key(|row| row.0);
    rows.into_iter().map(|(_, source, index)| (source, index)).collect()
}

pub(super) fn position<T: PartialEq>(rows: &[T], selected: Option<&T>, key: &str) -> Option<usize> {
    match key {
        "home" => (!rows.is_empty()).then_some(0),
        "end" => rows.len().checked_sub(1),
        "up" | "down" => step(rows, selected, key == "up"),
        _ => None,
    }
}

fn step<T: PartialEq>(rows: &[T], selected: Option<&T>, up: bool) -> Option<usize> {
    let last = rows.len().checked_sub(1)?;
    let index = selected.and_then(|key| rows.iter().position(|row| row == key));
    Some(match (index, up) {
        (None, true) => last,
        (None, false) => 0,
        (Some(at), true) => at.saturating_sub(1),
        (Some(at), false) => (at + 1).min(last),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn endpoints_recover_after_a_target_disappears() {
        let rows = [8, 2, 6];
        assert_eq!(position(&rows, Some(&4), "end"), Some(2));
        assert_eq!(position(&rows, Some(&6), "home"), Some(0));
        assert_eq!(position::<usize>(&[], None, "end"), None);
        assert_eq!(position::<usize>(&[], None, "home"), None);
    }

    #[test]
    fn path_fallbacks_are_neither_labels_nor_search_terms() {
        for value in ["/Users/me/.private", r"C:\Users\me", r"\\host\share", "file:///private", "~/notes"] {
            assert!(metadata(value).is_none());
        }
        assert_eq!(metadata("  Parser / review  "), Some("Parser / review"));
    }

    #[test]
    fn only_visible_bindings_receive_their_own_live_and_saved_jumps() {
        let hits = ["gone", "child", "foreign", "main", "child", "", "Child"];
        let resolve = |rows: &[(usize, &str, bool)]| destinations(rows.iter().copied(), hits.into_iter());
        let shown = [(7, "child", false), (2, "main", true), (9, "", false)];
        assert_eq!(resolve(&shown), [(1, 7), (4, 7), (3, 2)]);
        assert_eq!(resolve(&[(2, "main", true)]), [(3, 2)]);
        assert_eq!(resolve(&[(6, "foreign", false), (3, "", true)]), [(2, 6), (5, 3)]);
        assert_eq!(resolve(&shown), [(1, 7), (4, 7), (3, 2)]);
    }

    #[test]
    fn current_stays_reachable_and_only_recorded_work_moves_a_thread() {
        let chats = [(0,"x",false,Some(12)), (1,"",true,None), (2,"y",false,None),
            (3,"x",false,None), (4,"",false,None), (5,"z",false,Some(9))];
        let events = [("y",20), ("",100), ("y",2), ("Z",99)];
        let order = |oldest| groups(chats.into_iter(), events.into_iter(), oldest, true);
        assert_eq!(order(false), [1,2,0,5]);
        assert_eq!(order(true), [1,5,0,2]);
    }

    #[test]
    fn activity_survives_missing_rows_and_repeated_scope_changes() {
        let chats = [(0,"main",false,None), (1,"main",true,Some(3)), (2,"child",false,Some(1)),
            (3,"lost",false,None), (4,"other",false,Some(6))];
        let events = [("child",9), ("another-assistant",99), ("child",2)];
        for _ in 0..2 {
            assert_eq!(groups(chats.into_iter(), events.into_iter(), false, false), [2,4,1,3]);
            assert_eq!(groups(chats.into_iter(), events.into_iter(), true, false), [1,4,2,3]);
            assert_eq!(groups(chats.into_iter(), events.into_iter(), false, true), [1,2,4,3]);
        }
    }

    #[test]
    fn keyboard_steps_from_the_same_target_after_insertion() {
        assert_eq!(step(&[5,3,7], Some(&3), false), Some(2));
        assert_eq!(step(&[5,3,7], Some(&5), true), Some(0));
        assert_eq!(step(&[5,3,7], None, true), Some(2));
        assert_eq!(step::<usize>(&[], None, false), None);
    }
}
