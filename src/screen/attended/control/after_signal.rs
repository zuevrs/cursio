//! Polling hint only. The adapter still checks the full observation independently.

#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) struct Button<'a> {
    pub handle: &'a str,
    pub role: &'a str,
    pub name: &'a str,
    pub enabled: bool,
}

/// A reference selects a slot in the original frame only. A replacement
/// may have a completely different handle. Never follow a moving neighbour.
pub(super) fn settled(before: &[Button<'_>], after: &[Button<'_>], reference: Option<&str>, name: Option<&str>) -> bool {
    if before.len() != after.len() || (reference.is_none() && name.is_none()) {
        return false;
    }
    let normalized = |name: &str| name.trim().to_lowercase();
    let label = name.map(normalized);
    let mut matched = false;
    for (old, new) in before.iter().zip(after) {
        if !old.role.eq_ignore_ascii_case(new.role) {
            return false;
        }
        let previous = normalized(old.name);
        let current = normalized(new.name);
        let selected = match reference {
            Some(handle) => handle == old.handle,
            None => label.as_ref() == Some(&previous),
        };
        if !selected {
            if previous != current || old.enabled != new.enabled { return false }
            continue;
        }
        if matched || !old.enabled || previous.is_empty() || current.is_empty()
            || label.as_ref().is_some_and(|expected| expected != &previous)
            || before.iter().filter(|b| normalized(b.name) == previous).count() != 1
            || after.iter().filter(|b| normalized(b.name) == current).count() != 1
        {
            return false;
        }
        let disabled = previous == current && !new.enabled;
        let replaced = previous != current && new.enabled;
        if !disabled && !replaced { return false }
        matched = true;
    }
    matched
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn unrelated_churn_then_delayed_effect_and_no_repeat() {
        let control = |handle, name| Button { handle, name, role: "AXButton", enabled: true };
        let initial = [control("a", "Amber"), control("b", "Cobalt")];
        let busy = [control("b", "Amber"), control("a", "Violet")];
        let ready = [control("c", "Jade"), control("d", "Cobalt")];
        let mut reads = [busy, initial, ready, initial].into_iter();
        assert!(reads.by_ref().any(|frame| settled(&initial, &frame, Some("a"), None)));
        assert_eq!(reads.len(), 1);
        assert!(!settled(&initial, &ready, Some("expired"), None));
        assert!(!settled(&initial, &initial, None, Some("Amber")));
        assert!(!settled(&initial, &busy, None, Some("Amber")));
        assert!(!settled(&initial, &[ready[0], control("e", ready[0].name)], Some("a"), None));
        assert!(!settled(&initial, &ready, Some("a"), Some(initial[1].name)));
        let mut disabled = initial;
        disabled[1].enabled = false;
        assert!(settled(&initial, &disabled, None, Some("Cobalt")));
        assert!(!settled(&disabled, &initial, None, Some("Cobalt")));
    }
}
