use crate::update_version::is_newer;

/// Partial releases must not retire an offer or become the saved launcher.
pub(crate) fn reaches(target: Option<&str>, actual: &str) -> bool {
    target.is_none_or(|goal| actual == goal || is_newer(goal, actual))
}

/// A Thread may request an upgrade without a feed. Only a specific
/// outstanding offer can be satisfied by the preflight probe.
pub(super) fn covered(before: Option<&str>, target: Option<&str>, actual: &str) -> bool {
    let (Some(old), Some(goal)) = (before, target) else { return false };
    is_newer(old, goal) && reaches(target, actual)
}

/// An offer can advance independently of the installed file. A concurrent
/// reading of a different installation takes precedence over an old reply.
pub(crate) fn accepts(before: Option<&str>, current: Option<&str>, same_file: bool, now: &str) -> bool {
    same_file && (current == Some(now) || before == current)
}

/// A remote workspace has no authority to run the local card, even when
/// an action from a prior frame arrives with a valid key.
pub(crate) fn local_action(remote: bool, busy: bool) -> bool {
    !remote && !busy
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_an_idle_local_card_can_start() {
        assert!(local_action(false, false));
        assert!(!local_action(true, false));
        assert!(!local_action(false, true));
        assert!(!local_action(true, true));
    }

    #[test]
    fn only_a_measured_offer_suppresses_the_installer() {
        let covered_by = |actual| covered(Some("18.6.1"), Some("19.4.9"), actual);
        assert!(covered_by("19.4.9"));
        assert!(covered_by("19.5.0"));
        assert!(!covered_by("19.4.8"));
        assert!(!covered_by("unknown"));
        assert!(!covered(Some("18.6.1"), None, "19.5.0"));
    }

    #[test]
    fn a_replaced_file_or_a_later_read_wins_over_a_delayed_reply() {
        let old = Some("18.6.1");
        assert!(accepts(old, old, true, "19.4.9"));
        assert!(!accepts(old, old, false, "19.4.9"));
        assert!(!accepts(old, Some("20.0.0"), true, "19.4.9"));
        assert!(!accepts(old, None, true, "19.4.9"));
        assert!(!accepts(old, Some("19.4.9"), false, "19.4.9"));
    }
}
