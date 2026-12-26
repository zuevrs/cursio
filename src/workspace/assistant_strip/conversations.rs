//! Window-local disclosure survives assistant snapshots and title changes.
use std::collections::BTreeSet;

#[derive(Default)]
pub struct Branches {
    pub limit: std::cell::Cell<Option<f32>>,
    pub open: BTreeSet<String>,
    pub all: BTreeSet<String>,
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

#[cfg(test)]
mod tests {
    use super::*;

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
