//! Disclosure by stable assistant id survives assistant snapshots and title changes.
use std::collections::BTreeSet;

pub struct Branches {
    pub scroll: super::ScrollHandle,
    pub revealed: std::cell::RefCell<Option<(String, usize)>>,
    pub drawn: std::cell::Cell<f32>,
    pub limit: std::cell::Cell<Option<f32>>,
    pub open: BTreeSet<String>,
    pub all: BTreeSet<String>,
}

impl Default for Branches {
    fn default() -> Self {
        #[cfg(not(test))]
        if let Ok(text) = std::fs::read_to_string(path()) {
            return Self::decode(&text, |id| crate::assistants::id::AssistantId::parse(id).is_some());
        }
        Self::decode("", |_| false)
    }
}

#[cfg(not(test))]
fn path() -> std::path::PathBuf {
    crate::config::data_dir().join("assistant-disclosure.tsv")
}

impl Branches {
    fn decode(text: &str, valid: impl Fn(&str) -> bool) -> Self {
        let mut state = Self {
            scroll: Default::default(),
            revealed: Default::default(),
            drawn: Default::default(), limit: Default::default(), open: BTreeSet::new(), all: BTreeSet::new(),
        };
        for row in text.lines() {
            if let Some((kind, id)) = row.split_once('\t').filter(|(_, id)| valid(id)) {
                match kind {
                    "open" => { state.open.insert(id.into()); }
                    "all" => { state.all.insert(id.into()); }
                    _ => {}
                }
            }
        }
        state
    }

    fn encode(&self) -> String {
        let mut text = String::new();
        for (kind, set) in [("open", &self.open), ("all", &self.all)] {
            for id in set {
                text.push_str(&format!("{kind}\t{id}\n"));
            }
        }
        text
    }

    pub fn save(&self) -> std::io::Result<()> {
        #[cfg(not(test))]
        {
            let file = path();
            crate::atomic_file::make_private_folders(file.parent().ok_or(std::io::ErrorKind::InvalidInput)?)?;
            crate::atomic_file::write(&file, self.encode().as_bytes(), crate::atomic_file::PRIVATE)?;
        }
        Ok(())
    }
}

pub fn toggle(set: &mut BTreeSet<String>, key: &str) {
    if !set.remove(key) {
        set.insert(key.to_owned());
    }
}

pub const RECENT: usize = 3;

pub fn visible(count: usize, all: bool, selected: Option<usize>) -> Vec<usize> {
    let mut indices: Vec<_> = (0..if all { count } else { count.min(RECENT) }).collect();
    if let Some(index) = selected.filter(|&index| index >= indices.len() && index < count) {
        indices[RECENT - 1] = index;
    }
    indices
}

/// Keep the current Thread and an actionable unread row in a folded list.
/// Preserve time order and leave overflow reachable for all other results.
pub fn recent_indices(count: usize, all: bool, selected: Option<usize>, unread: Option<usize>) -> Vec<usize> {
    let mut indices = visible(count, all, selected);
    if let Some(index) = unread.filter(|&index| index < count && !indices.contains(&index))
        && let Some(place) = indices.iter_mut().rev().find(|i| Some(**i) != selected)
    {
        *place = index;
        indices.sort_unstable();
    }
    indices
}

/// Measure the same stack the sidebar paints. Keep room for project navigation
/// even while a family is open or a long history is being browsed.
pub fn budget(available: f32, reserve: f32) -> f32 {
    let room = available.max(0.0);
    (room - reserve).min(room * 0.72).max(room * 0.5)
}

/// The first conversation is the assistant's current default. Additional
/// conversations share the remaining slots with the selection and unread work.
pub fn projection(count: usize, open: bool, all: bool, selected: Option<usize>, unread: Option<usize>) -> Vec<usize> {
    if !open || count == 0 {
        return selected.filter(|&index| index < count).into_iter().collect();
    }
    recent_indices(count, all, selected, unread)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn workers_do_not_disclose_a_branch_or_displace_its_primary() {
        for count in 1..50 {
            for all in [true, false] {
                assert_eq!(projection(count, false, all, Some(count - 1), Some(0)), [count - 1]);
                assert!(projection(count, false, all, None, Some(0)).is_empty());
                let rows = projection(count, true, all, Some(count - 1), Some(count / 2));
                assert_eq!(rows.first(), Some(&0));
                assert!(rows.contains(&(count - 1)) && rows.contains(&(count / 2)));
                assert_eq!(rows.len(), if all { count } else { count.min(RECENT) });
            }
        }
        assert!(projection(0, true, true, Some(99), None).is_empty());
    }

    #[test]
    fn updating_one_history_does_not_change_another_owners_choice() {
        let mut state = Branches::decode("open\ta\nall\ta\nopen\tb\nall\tbad", |id| matches!(id, "a" | "b"));
        let project = |state: &Branches, id: &str, count| {
            projection(count, state.open.contains(id), state.all.contains(id), None, Some(7))
        };
        let other = project(&state, "b", 9);
        for count in [0, 8, 1, 21, 0, 3] {
            toggle(&mut state.open, "a");
            state = Branches::decode(&state.encode(), |id| matches!(id, "a" | "b"));
            assert_eq!(project(&state, "b", 9), other);
            assert_eq!(project(&state, "a", count).len(), if state.open.contains("a") { count } else { 0 });
        }
    }

    #[test]
    fn resizing_returns_space_to_both_lists() {
        assert_eq!(budget(-10.0, 100.0), 0.0);
        for size in 1..2000 {
            let room = size as f32;
            assert!(budget(room, 100.0) > 0.0 && budget(room, 100.0) < room);
            assert!(budget(room, 100.0) <= budget(room + 1.0, 100.0));
        }
    }

    #[test]
    fn unread_and_current_survive_recency_changes_together() {
        for selected in 0..10 {
            for unread in 0..10 {
                let rows = recent_indices(10, false, Some(selected), Some(unread));
                assert!(rows.contains(&selected) && rows.contains(&unread));
                assert!(rows.windows(2).all(|pair| pair[0] < pair[1]));
                assert_eq!(rows.len(), RECENT);
            }
        }
        assert_eq!(recent_indices(1, false, Some(4), Some(7)), vec![0]);
    }

    #[test]
    fn restart_preserves_collapsed_overflow_and_ignores_invalid_ids() {
        let state = Branches::decode("open\ta\nall\tb\nopen\tbad\nunknown\tb", |id| matches!(id, "a" | "b"));
        let restored = Branches::decode(&state.encode(), |_| true);
        assert_eq!(restored.open, BTreeSet::from(["a".into()]));
        assert_eq!(restored.all, BTreeSet::from(["b".into()]));
    }

    #[test]
    fn folding_one_keeps_other_branches_and_overflow_choices() {
        let mut state = Branches::default();
        toggle(&mut state.open, "a");
        toggle(&mut state.open, "b");
        toggle(&mut state.all, "a");
        toggle(&mut state.open, "a");
        assert!(state.open.contains("b") && !state.open.contains("a"));
        toggle(&mut state.open, "a");
        assert!(state.all.contains("a"));
    }

    #[test]
    fn recent_keeps_selection_once_and_handles_removed_threads() {
        for count in 0..20 {
            for selected in 0..22 {
                let rows = visible(count, false, Some(selected));
                assert_eq!(rows.len(), count.min(RECENT));
                assert!(rows.windows(2).all(|pair| pair[0] < pair[1]));
                assert_eq!(rows.contains(&selected), selected < count);
                assert_eq!(visible(count, true, Some(selected)), (0..count).collect::<Vec<_>>());
            }
        }
    }
}
