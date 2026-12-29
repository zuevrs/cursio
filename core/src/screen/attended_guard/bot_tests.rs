//! A bot prepares and never works: it is given no lease, and it gets nothing out of the lease of an agent.

use super::rig::*;
use super::*;
use serde_json::json;

/// The host of the Thread that holds the lease, when what asks is not its agent.
fn bot() -> Facts {
    Facts { caller: Caller::Bot, ..facts() }
}

#[test]
fn a_bot_may_look_and_may_do_nothing_else() {
    for op in Op::ALL {
        let verdict = held().decide(&minimal(op), &bot(), NOW + 1);
        if op.is_view() {
            assert!(verdict.is_allowed(), "{}", op.word());
        } else {
            assert_eq!(denied(verdict), Reason::BotPreparesOnly, "{}", op.word());
        }
    }
}

#[test]
fn a_bot_that_looks_is_kept_out_of_the_same_places_as_an_agent() {
    for change in [|window: &mut WindowFacts| window.own = true, |window: &mut WindowFacts| window.protected = true] {
        let host = Facts { caller: Caller::Bot, ..host_with(change) };
        for op in [Op::Preview, Op::Show] {
            assert!(!held().decide(&minimal(op), &host, NOW + 1).is_allowed(), "{}", op.word());
        }
    }
}

#[test]
fn what_a_bot_learns_of_the_lease_is_the_same_whatever_it_says() {
    let mut guard = held();
    for word in [LEASE, "lease-9", "l"] {
        let request = with(minimal(Op::Act), "lease", json!(word));
        assert_eq!(denied(guard.decide(&request, &bot(), NOW + 1)), Reason::BotPreparesOnly, "{word}");
    }
    // Not even whether there is one.
    let mut none = Guard::new();
    assert_eq!(denied(none.decide(&minimal(Op::Act), &bot(), NOW + 1)), Reason::BotPreparesOnly);
}

#[test]
fn what_a_bot_asks_leaves_the_lease_as_it_was() {
    let mut guard = held();
    for op in [Op::Pause, Op::Stop, Op::Resume, Op::Act, Op::Replay] {
        assert_eq!(denied(guard.decide(&minimal(op), &bot(), NOW + 1)), Reason::BotPreparesOnly, "{}", op.word());
    }
    let holder = guard.holder(NOW + 2).expect("the lease is still held");
    assert_eq!(holder.paused, None, "a bot does not hold a lease still");
    assert!(guard.decide(&minimal(Op::Act), &facts(), NOW + 3).is_allowed(), "and the agent goes on");
}

#[test]
fn a_bot_is_given_no_lease_and_what_it_is_not_given_is_nowhere() {
    let mut guard = Guard::new();
    assert_eq!(guard.give(Grant { caller: Caller::Bot, ..grant() }, NOW), Err(Reason::BotPreparesOnly));
    assert_eq!(guard.holder(NOW), None);
    assert_eq!(denied(guard.decide(&minimal(Op::Act), &facts(), NOW + 1)), Reason::NoLease);
    guard.give(grant(), NOW + 2).expect("the agent is given the same one when the person says yes for it");
}

#[test]
fn a_bot_puts_no_question_to_the_person() {
    let mut guard = held_long();
    assert_eq!(denied(guard.decide(&sends(), &bot(), NOW + 1)), Reason::BotPreparesOnly);
    assert_eq!(guard.pending(NOW + 1), None, "nothing is asked of a person for a bot");
    assert_eq!(guard.approve(1, Channel::Screen, NOW + 2), Err(Reason::NoAsk));
}

#[test]
fn a_yes_that_was_for_the_agent_is_not_used_by_a_bot_and_not_spoiled_by_it() {
    let mut guard = held_long();
    assert_eq!(denied(guard.decide(&sends(), &facts(), NOW + 1)), Reason::ApprovalNeeded);
    let ask = guard.pending(NOW + 1).expect("a question is open").id;
    guard.approve(ask, Channel::Screen, NOW + 2).expect("the person says yes");
    assert_eq!(denied(guard.decide(&sends(), &bot(), NOW + 3)), Reason::BotPreparesOnly);
    assert!(guard.decide(&sends(), &facts(), NOW + 4).is_allowed(), "the yes is still for the agent");
}

#[test]
fn a_permit_does_not_pass_to_a_bot_on_the_way_to_the_doing() {
    let mut guard = held();
    let permit = allowed(&mut guard, Op::Act, NOW + 1);
    assert_eq!(denied_of(guard.execute(permit, &bot(), NOW + 2)), Reason::BotPreparesOnly);
}

#[test]
fn a_bot_of_another_thread_gets_nothing_out_of_a_lease_that_it_does_not_hold() {
    let host = Facts { caller: Caller::Bot, ..facts_of(OTHER) };
    // It names the Thread that holds the lease, which its connection does not belong to.
    assert_eq!(denied(held().decide(&minimal(Op::Act), &host, NOW + 1)), Reason::ThreadMismatch);
    // It names its own, with the word of the lease that it has got hold of.
    let claim = with(minimal(Op::Act), "thread", json!(OTHER));
    assert_eq!(denied(held().decide(&claim, &host, NOW + 1)), Reason::BotPreparesOnly);
}

#[test]
fn a_bot_cannot_say_in_a_request_what_it_is() {
    for key in ["caller", "agent", "bot", "role", "is_agent", "origin", "kind", "source"] {
        let request = with(minimal(Op::Act), key, json!("agent"));
        let reason = denied(held().decide(&request, &bot(), NOW + 1));
        assert!(matches!(reason, Reason::ForgedAuthority | Reason::UnknownKey), "{key}: {reason:?}");
    }
}
