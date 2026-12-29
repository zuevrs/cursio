use super::Delegation;

/// A pending decision may be retried before dispatch. Once sent, the
/// adapter must confirm that exact dispatch even for a single tool call.
pub(super) fn confirm(plan: &mut Delegation, epoch: u64, before: usize, awaiting: bool, verified: bool) -> bool {
    if awaiting && plan.dispatched() == before {
        return false;
    }
    if awaiting || !verified || plan.dispatched() != before + 1 {
        plan.refuse();
        return false;
    }
    plan.observed(epoch, before)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::{Arc, atomic::AtomicBool};

    #[test]
    fn a_partial_failure_retires_only_its_turn_and_approval_can_resume() {
        let start = || Delegation::new(73, Arc::new(AtomicBool::new(false)), "Press buttons Quartz and Larch");
        let (mut owner, first) = start();
        let (mut peer, second) = start();
        assert!(owner.consume(73, "quartz"));
        assert!(!confirm(&mut owner, 73, 0, false, false));
        assert!(!owner.consume(73, "larch"));
        assert!(first.report().is_none());
        assert!(!confirm(&mut peer, 73, 0, true, false));
        assert!(peer.consume(73, "quartz"));
        assert!(!confirm(&mut peer, 73, 0, false, true));
        assert!(second.report().is_none());
        assert!(peer.consume(73, "larch"));
        assert!(confirm(&mut peer, 73, 1, false, true));
        assert!(second.report().is_some());
        assert!(!peer.consume(73, "larch"));
    }

    #[test]
    fn a_receipt_without_dispatch_or_across_a_revocation_cannot_finish() {
        for dispatched in [false, true] {
            let (mut plan, turn) = Delegation::new(87, Arc::new(AtomicBool::new(false)), "Press button Indigo");
            if dispatched { assert!(plan.consume(87, "indigo")); }
            assert!(!confirm(&mut plan, if dispatched { 88 } else { 87 }, 0, false, true));
            assert!(turn.report().is_none());
            assert!(!plan.consume(87, "indigo"));
        }
    }
}
