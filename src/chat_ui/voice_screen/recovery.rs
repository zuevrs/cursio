/// A live Thread may preview its independent share without transferring
/// authority. A call-bound picture belongs only to the same conversation.
pub(super) fn combined(active: Option<u64>, recipient: Option<u64>) -> bool {
    active.is_some() && (recipient.is_none() || active == recipient)
}

/// Only a controller-issued handoff may bring another app forward.
pub(super) fn toggle<T>(paused: bool, handoff: Option<T>, pause: T, resume: T) -> T {
    if paused { handoff.unwrap_or(resume) } else { pause }
}

pub(super) fn same_share(owner: &str, generation: u64, call: Option<u64>, current: Option<&str>, stamp: u64, recipient: Option<u64>) -> bool {
    current == Some(owner) && generation == stamp && call == recipient
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn focus_loss_and_repeated_recovery_require_a_fresh_handoff() {
        for epoch in [3, 7] {
            assert_eq!(toggle(false, Some(epoch), 0, 1), 0);
            assert_eq!(toggle(true, Some(epoch), 0, 1), epoch);
            assert_eq!(toggle(true, None, 0, 1), 1);
            assert_eq!(toggle(false, None, 0, 1), 0);
        }
    }

    #[test]
    fn reopening_the_same_window_or_changing_assistants_invalidates_the_menu() {
        let valid = |owner, stamp, call| same_share("a", 9, Some(2), owner, stamp, call);
        assert!(valid(Some("a"), 9, Some(2)));
        assert!(!valid(Some("b"), 9, Some(2)));
        assert!(!valid(Some("a"), 10, Some(2)));
        assert!(!valid(Some("a"), 9, Some(3)));
        assert!(!valid(None, 9, None));
    }
}
