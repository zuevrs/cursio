//! Frame handles and positions expire. Compare the selected control in its
//! context and keep the other controls stable until the next dispatch.
#[derive(Clone, Debug, Eq, PartialEq)]
pub(crate) struct Control {
    pub parent: usize,
    pub role: String,
    pub name: String,
    pub enabled: bool,
    pub focused: bool,
    pub selected: Option<bool>,
    pub secure: bool,
}

impl Control {
    pub(super) fn same_state(&self, other: &Self) -> bool {
        self.role == other.role && self.name == other.name && self.enabled == other.enabled
            && self.selected == other.selected && !self.secure && !other.secure
    }

    pub(super) fn matches(&self, role: Option<&str>, name: &str) -> bool {
        role.is_none_or(|role| self.role.trim_start_matches("AX").eq_ignore_ascii_case(role.trim_start_matches("AX")))
            && self.name.trim().to_lowercase() == name.trim().to_lowercase()
    }
}

pub(super) fn unique(screen: &[Control], role: Option<&str>, name: &str) -> Option<usize> {
    let mut found = screen.iter().enumerate().filter_map(|(at, node)| node.matches(role, name).then_some(at));
    let at = found.next()?;
    found.next().is_none().then_some(at)
}

/// A press may disable the same control or substitute a unique, enabled
/// control in its place. An unrelated update cannot certify the press.
pub(super) fn pressed(before: &[Control], after: &[Control], at: usize) -> bool {
    let Some(old) = before.get(at) else { return false };
    let Some(new) = after.get(at) else { return false };
    !old.secure && !new.secure && old.enabled && old.parent == new.parent && old.role == new.role
        && before.len() == after.len()
        && before[..at] == after[..at] && before[at + 1..] == after[at + 1..]
        && !new.name.trim().is_empty()
        && unique(before, Some(&old.role), &old.name) == Some(at)
        && unique(after, Some(&new.role), &new.name) == Some(at)
        && if old.matches(Some(&new.role), &new.name) {
            !new.enabled || (old.selected.is_some() && new.selected.is_some() && old.selected != new.selected)
        } else {
            new.enabled && !before.iter().any(|other| other.matches(Some(&new.role), &new.name))
                && !after.iter().any(|other| other.matches(Some(&old.role), &old.name))
        }
}

pub(super) fn focused(before: &[Control], after: &[Control], at: usize) -> bool {
    before.len() == after.len() && before.get(at).is_some_and(|node| !node.focused && node.enabled && !node.secure)
        && after.get(at).is_some_and(|node| node.focused)
        && before.iter().zip(after).enumerate().all(|(index, (old, new))| {
            let mut expected = old.clone();
            expected.focused = index == at;
            expected == *new
        })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_expected_state_survives_a_relayout_but_rejects_another_outcome() {
        let recorded = Control {
            parent: 4, role: "button".into(), name: "Quartz".into(), enabled: true,
            focused: false, selected: None, secure: false,
        };
        let mut rebuilt = recorded.clone();
        rebuilt.parent = 9;
        rebuilt.focused = true;
        assert!(recorded.same_state(&rebuilt));
        rebuilt.name = "Agate".into();
        assert!(!recorded.same_state(&rebuilt));
        rebuilt.name = recorded.name.clone();
        rebuilt.enabled = false;
        assert!(!recorded.same_state(&rebuilt));
    }

    #[test]
    fn focus_and_toggle_have_distinct_observable_results() {
        let control = Control {
            parent: 0, role: "switch".into(), name: "Dusk".into(), enabled: true,
            focused: false, selected: Some(false), secure: false,
        };
        let before = [control];
        let mut after = before.clone();
        after[0].focused = true;
        assert!(focused(&before, &after, 0));
        assert!(!pressed(&before, &after, 0));
        after[0].selected = Some(true);
        assert!(pressed(&before, &after, 0));
        assert!(!focused(&before, &after, 0));
        after[0].secure = true;
        assert!(!pressed(&before, &after, 0));
        assert!(!focused(&before, &after, 0));
    }

    #[test]
    fn only_a_unique_local_effect_allows_the_next_dispatch() {
        let control = |name: &str| Control { parent: 1, role: "button".into(), name: name.into(), enabled: true, focused: false, selected: None, secure: false };
        let initial = [control("Juniper"), control("Ochre")];
        let mut current = initial.clone();
        let at = unique(&initial, Some("button"), "Ochre").unwrap();
        assert!(!pressed(&initial, &current, at));
        let mut ambiguous = initial.clone();
        ambiguous[0].name = current[at].name.to_uppercase();
        ambiguous[0].role = format!("AX{}", current[at].role);
        assert!(unique(&ambiguous, Some(&current[at].role), &current[at].name).is_none());
        current[0].enabled = false;
        assert!(!pressed(&initial, &current, at));
        current = initial.clone();
        current[at].enabled = false;
        assert!(pressed(&initial, &current, at));
        current[at] = control("Reed");
        assert!(pressed(&initial, &current, at));
        current[at].parent = 2;
        assert!(!pressed(&initial, &current, at));
        current[at] = current[0].clone();
        assert!(!pressed(&initial, &current, at));
        assert_eq!(unique(&current, None, "Juniper"), None);
        current.reverse();
        assert!(!pressed(&initial, &current[..1], at));
    }
}
