//! Disclosure by stable assistant id survives assistant snapshots and title changes.
use std::collections::BTreeSet;

pub struct Branches {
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
        let mut state = Self { limit: Default::default(), open: BTreeSet::new(), all: BTreeSet::new() };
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

#[cfg(test)]
mod tests {
    use super::*;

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
