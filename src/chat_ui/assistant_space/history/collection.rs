//! Keep ownership separate from display position. An empty binding is the local
//! unnamed Thread and must never collect workers whose caller is missing.
pub(super) fn groups<'a>(
    chats: impl Iterator<Item = (usize, &'a str, bool, Option<u64>)>,
    activity: impl Iterator<Item = (&'a str, u64)>,
    oldest: bool,
) -> Vec<usize> {
    let mut latest = std::collections::HashMap::new();
    for (binding, at) in activity.filter(|(binding, _)| !binding.is_empty()) {
        let stamp = latest.entry(binding).or_insert(at);
        *stamp = (*stamp).max(at);
    }
    let mut seen = std::collections::HashSet::new();
    let mut rows = Vec::new();
    let mut home = None;
    for (index, binding, here, at) in chats {
        if here {
            home = Some(index);
        } else if !binding.is_empty() && seen.insert(binding) {
            rows.push((index, at.max(latest.get(binding).copied())));
        }
    }
    rows.sort_by_key(|(_, at)| std::cmp::Reverse(*at));
    if oldest {
        rows.reverse();
    }
    home.into_iter().chain(rows.into_iter().map(|(index, _)| index)).collect()
}

pub(super) fn step<T: PartialEq>(rows: &[T], selected: Option<&T>, up: bool) -> Option<usize> {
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
    fn current_stays_reachable_and_only_recorded_work_moves_a_thread() {
        let chats = [(0,"x",false,Some(12)), (1,"",true,None), (2,"y",false,None),
            (3,"x",false,None), (4,"",false,None), (5,"z",false,Some(9))];
        let events = [("y",20), ("",100), ("y",2), ("Z",99)];
        let order = |oldest| groups(chats.into_iter(), events.into_iter(), oldest);
        assert_eq!(order(false), [1,2,0,5]);
        assert_eq!(order(true), [1,5,0,2]);
    }

    #[test]
    fn keyboard_steps_from_the_same_target_after_insertion() {
        assert_eq!(step(&[5,3,7], Some(&3), false), Some(2));
        assert_eq!(step(&[5,3,7], Some(&5), true), Some(0));
        assert_eq!(step(&[5,3,7], None, true), Some(2));
        assert_eq!(step::<usize>(&[], None, false), None);
    }
}
