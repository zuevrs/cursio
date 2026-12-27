//! A replacement is a new proposal. A replay still addresses the original receipt.
use crate::assistant_tasks::phase::{Outcome, Phase, Reason};
use crate::assistant_tasks::record::{Delivery, FollowState, Operation, Origin};

pub(super) fn eligible(task: &Operation) -> bool {
    matches!(task.origin, Origin::OnDemand) && task.host.is_empty() && task.account.is_empty()
        && task.caller.host.is_empty() && task.caller.binding.is_some()
        && task.start.is_none() && task.stopping.is_none() && task.replaced_by.is_none()
        && !task.asks.iter().any(|ask| ask.is_live())
        && confirmed(task.phase, task.outcome, task.reason, &task.delivery, task.follows.iter().map(|one| &one.state))
}

fn confirmed<'a>(phase: Phase, outcome: Option<Outcome>, reason: Option<Reason>, delivery: &Delivery,
    mut follows: impl Iterator<Item = &'a FollowState>) -> bool {
    matches!((phase, outcome, reason),
        (Phase::Ended, Some(Outcome::Failed | Outcome::Stopped), None | Some(Reason::Stopped | Reason::Gone))
        | (Phase::Interrupted, None, Some(Reason::Stopped | Reason::Gone)))
        && !matches!(delivery, Delivery::Sending { .. } | Delivery::Unproven { .. })
        && follows.all(|state| matches!(state, FollowState::Sent { .. } | FollowState::Refused { .. }))
}

// Stable across a repeated click and a lost reply. This is an idempotency
// key, never a credential. The tool scopes its argument before it arrives.
pub(super) fn fresh_press(task: &Operation) -> String {
    replacement(task.id.as_str())
}

fn replacement(id: &str) -> String {
    format!("reissue-{id}")
}

pub(super) fn candidate(press: &str) -> bool {
    press.starts_with("reissue-") || press.rsplit_once('-').is_some_and(|(_, digest)| digest.len() == 64)
}

fn addresses(id: &str, press: &str) -> bool {
    let next = replacement(id);
    press == next || press.rsplit_once('-').is_some_and(|(_, digest)| {
        digest.len() == 64 && digest == crate::sha256::hex(next.as_bytes())
    })
}

// Neither a supplied key nor a matching project can authorize another
// binding. Even a scoped key has to pass the current caller check.
pub(super) fn same_source<T: Eq, C: Eq>(expected: (&T, &C), actual: (&T, &C)) -> bool {
    expected == actual
}

pub(super) fn needs_review(task: &Operation, press: &str) -> bool {
    addresses(task.id.as_str(), press)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_confirmed_failure_or_stop_can_be_replaced() {
        let delivered = Delivery::Delivered { at: 73, receipt: "parent".into() };
        for phase in Phase::ALL {
            let stopped = confirmed(phase, None, Some(Reason::Stopped), &delivered, [].iter());
            assert_eq!(stopped, phase == Phase::Interrupted);
        }
        for outcome in [Outcome::Failed, Outcome::Stopped] {
            let check = |delivery: &Delivery, messages: &[FollowState]| {
                confirmed(Phase::Ended, Some(outcome), None, delivery, messages.iter())
            };
            assert!(!check(&Delivery::Sending { at: 31, run: "lost".into() }, &[]));
            assert!(!check(&Delivery::Unproven { at: 31, why: String::new() }, &[]));
            assert!(!check(&delivered, &[FollowState::Sent { at: 8 }, FollowState::Claimed]));
            assert!(!check(&delivered, &[FollowState::Unproven { why: String::new() }]));
            assert!(check(&delivered, &[FollowState::Refused { why: String::new() }]));
        }
        for outcome in [Outcome::Done, Outcome::Blocked, Outcome::Dropped] {
            assert!(!confirmed(Phase::Ended, Some(outcome), None, &delivered, [].iter()));
        }
    }

    #[test]
    fn the_same_request_cannot_cross_an_owner_or_conversation_boundary() {
        let source = (&19, &("agent-a", "thread-8", 51));
        assert!(same_source(source, source));
        assert!(!same_source(source, (&91, source.1)));
        assert!(!same_source(source, (&19, &("agent-b", "thread-8", 51))));
        assert!(!same_source(source, (&19, &("agent-a", "thread-8", 50))));
        assert!(!same_source(source, (&19, &("agent-a", "thread-9", 51))));
    }

    #[test]
    fn repeated_recovery_has_one_new_identity_per_operation() {
        for id in ["north/branch", "a-19", "neighbor-τ"] {
            let next = replacement(id);
            assert_ne!(next, id);
            assert_eq!(next, replacement(id));
            assert!(candidate(&next) && addresses(id, &next));
            let scoped = format!("mcp-scope-{}", crate::sha256::hex(next.as_bytes()));
            assert!(candidate(&scoped) && addresses(id, &scoped));
            assert!(!addresses(id, &format!("{scoped}0")));
            assert!(!addresses(id, &replacement(&next)));
            assert!(!addresses("unrelated", &scoped));
        }
    }
}
