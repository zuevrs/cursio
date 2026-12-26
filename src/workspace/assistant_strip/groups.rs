//! Local presentation only. The file contains opaque assistant IDs, numbers and their display names.
//! A destination is checked against the snapshot that supplied the menu.
use std::collections::{BTreeMap, BTreeSet};

#[derive(Clone, Default, PartialEq, Eq)]
pub(super) struct Groups(BTreeMap<String, u64>, BTreeMap<u64, String>);

#[derive(Clone, Copy)]
pub(super) enum Target {
    New,
    Existing(u64),
    Remove,
}

impl Groups {
    pub(super) fn group(&self, id: &str) -> Option<u64> {
        self.0.get(id).copied()
    }

    pub(super) fn apply(&mut self, picked: &BTreeSet<String>, active: &BTreeSet<String>, target: Target) -> bool {
        if picked.is_empty() || !picked.is_subset(active) {
            return false;
        }
        let destination = match target {
            Target::New => {
                let Some(next) = self.0.values().max().copied().unwrap_or(0).checked_add(1) else {
                    return false;
                };
                Some(next)
            }
            Target::Existing(group) => {
                if !active.iter().any(|id| self.group(id) == Some(group)) {
                    return false;
                }
                Some(group)
            }
            Target::Remove => None,
        };
        for id in picked {
            if let Some(number) = destination {
                self.0.insert(id.clone(), number);
            } else {
                self.0.remove(id);
            }
        }
        self.1.retain(|number, _| self.0.values().any(|id| id == number));
        true
    }

    pub(super) fn name(&self, number: u64) -> Option<&str> {
        self.1.get(&number).map(String::as_str)
    }

    pub(super) fn rename(&mut self, number: u64, name: &str) -> bool {
        if !self.0.values().any(|id| *id == number) || !valid_name(name) {
            return false;
        }
        self.1.insert(number, name.to_owned());
        true
    }

    pub(super) fn read(text: &str, valid: impl Fn(&str) -> bool) -> Option<Self> {
        let mut groups = Self::default();
        for row in text.lines() {
            let (id, value) = row.split_once('\t')?;
            if let Some(key) = id.strip_prefix('#') {
                let number = key.parse::<u64>().ok()?;
                if groups.1.contains_key(&number) || !groups.rename(number, value) {
                    return None;
                }
                continue;
            }
            let number = value.parse::<u64>().ok()?;
            if !valid(id) || number == 0 || groups.0.insert(id.to_owned(), number).is_some() {
                return None;
            }
        }
        Some(groups)
    }

    pub(super) fn encode(&self) -> String {
        use std::fmt::Write as _;
        let mut rows = String::new();
        for (id, number) in &self.0 {
            let _ = writeln!(rows, "{id}\t{number}");
        }
        for (number, name) in &self.1 {
            let _ = writeln!(rows, "#{number}\t{name}");
        }
        rows
    }
}

pub(super) fn valid_name(name: &str) -> bool {
    !name.is_empty() && name.trim() == name && name.len() <= 192 && !name.chars().any(char::is_control)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ids(names: &[&str]) -> BTreeSet<String> {
        names.iter().map(|name| name.to_string()).collect()
    }

    #[test]
    fn move_across_groups_and_back_by_identity() {
        let active = ids(&["a", "b", "c"]);
        let mut groups = Groups::default();
        assert!(groups.apply(&ids(&["a", "b"]), &active, Target::New));
        assert!(groups.apply(&ids(&["c"]), &active, Target::New));
        let other = groups.group("c").unwrap();
        assert!(groups.apply(&ids(&["b"]), &active, Target::Existing(other)));
        assert_ne!(groups.group("a"), groups.group("b"));
        assert_eq!(groups.group("b"), groups.group("c"));
        let mut restored = Groups::read(&groups.encode(), |_| true).unwrap();
        assert!(restored == groups);
        assert!(restored.apply(&ids(&["b", "c"]), &active, Target::Remove));
        assert_eq!(restored.group("a"), groups.group("a"));
        assert_eq!(restored.group("b"), None);
        assert_eq!(restored.group("c"), None);
    }

    #[test]
    fn stale_selection_or_hidden_destination_refuses_the_whole_move() {
        let active = ids(&["a", "b"]);
        let mut groups = Groups::read("c\t1\n", |_| true).unwrap();
        let before = groups.clone();
        assert!(!groups.apply(&ids(&["a", "c"]), &active, Target::New));
        assert!(!groups.apply(&active, &active, Target::Existing(1)));
        assert!(!groups.apply(&BTreeSet::new(), &active, Target::Remove));
        assert!(groups == before);
    }

    #[test]
    fn names_stay_with_their_group_only_as_long_as_it_has_members() {
        let active = ids(&["a", "b"]);
        let mut groups = Groups::default();
        assert!(groups.apply(&active, &active, Target::New));
        let g = groups.group("a").unwrap();
        assert!(groups.rename(g, "Проверка"));
        assert!(!groups.rename(g, "wrong\tname"));
        assert!(!groups.rename(g + 1, "wrong group"));
        let mut restored = Groups::read(&groups.encode(), |_| true).unwrap();
        assert_eq!(restored.name(g), Some("Проверка"));
        assert!(restored.apply(&ids(&["a"]), &active, Target::Remove));
        assert_eq!(restored.name(g), Some("Проверка"));
        assert!(restored.apply(&ids(&["b"]), &active, Target::Remove));
        assert!(restored.encode().is_empty());
    }

    #[test]
    fn never_rewrite_partial_or_ambiguous_data() {
        for text in ["a\t1\nb", "a\t1\na\t2", "a\t0", "bad\t2"] {
            assert!(Groups::read(text, |id| id == "a").is_none());
        }
    }
}
