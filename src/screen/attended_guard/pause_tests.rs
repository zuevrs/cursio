//! Holding a lease still: what stops work, what flushes, and what it takes to go on.

use super::rig::*;
use super::*;
use serde_json::json;

/// The events that hold a lease still, with what each holds it for.
const HOLDS: [(HostEvent, Cause); 3] = [
    (HostEvent::Voice, Cause::Voice),
    (HostEvent::Clarify, Cause::Clarify),
    (HostEvent::Escape, Cause::Escape),
];

fn paused_of(guard: &Guard, at: Millis) -> Option<Cause> {
    guard.holder(at).and_then(|holder| holder.paused)
}

#[test]
fn temporary_interruptions_hold_the_lease_still() {
    for (event, cause) in HOLDS {
        let mut guard = held_still_by(event);
        assert_eq!(paused_of(&guard, AT), Some(cause), "{event:?}");
        for op in [Op::Act, Op::Replay] {
            assert_eq!(denied(guard.decide(&minimal(op), &facts(), AT)), Reason::Paused, "{event:?} {}", op.word());
        }
    }
}

#[test]
fn an_event_voids_what_was_allowed_before_it() {
    for (event, _) in HOLDS {
        for op in [Op::Act, Op::Replay, Op::Preview, Op::Show] {
            let mut guard = held();
            let before = allowed(&mut guard, op, NOW + 1);
            guard.event(event, AT);
            // Work is told that the lease is held still, which says most; a look, that what was allowed is void.
            let expected = if op.is_view() { Reason::Flushed } else { Reason::Paused };
            assert_eq!(denied_of(guard.execute(before, &facts(), AT + 1)), expected, "{event:?} {}", op.word());
        }
    }
}

#[test]
fn a_look_goes_on_while_the_lease_is_held_still() {
    let mut guard = held_still_by(HostEvent::Voice);
    for (op, at) in [(Op::Preview, AT + 1), (Op::Show, AT + 10)] {
        let permit = allowed(&mut guard, op, at);
        assert!(guard.execute(permit, &facts(), at + 1).is_ok(), "{}", op.word());
    }
}

#[test]
fn work_goes_on_after_it_has_been_quiet_and_not_before() {
    let mut guard = held_still_by(HostEvent::Voice);
    for at in [AT, AT + 1, AT + RESUME_QUIET_MS - 1] {
        assert_eq!(denied(guard.decide(&minimal(Op::Resume), &facts(), at)), Reason::TooSoon, "at {at}");
        assert!(guard.holder(at).is_some_and(|holder| holder.paused.is_some()), "a refusal does not go on");
    }
    assert!(guard.decide(&minimal(Op::Resume), &facts(), AT + RESUME_QUIET_MS).is_allowed());
    assert_eq!(paused_of(&guard, AT + RESUME_QUIET_MS), None);
    assert!(guard.decide(&minimal(Op::Act), &facts(), AT + RESUME_QUIET_MS).is_allowed());
}

#[test]
fn what_was_allowed_before_the_pause_stays_void_after_going_on() {
    let mut guard = held();
    let before = allowed(&mut guard, Op::Act, NOW + 1);
    guard.event(HostEvent::Voice, AT);
    let on = AT + RESUME_QUIET_MS;
    assert!(guard.decide(&minimal(Op::Resume), &facts(), on).is_allowed());
    assert_eq!(denied_of(guard.execute(before, &facts(), on)), Reason::Flushed);
}

#[test]
fn every_new_thing_starts_the_quiet_again() {
    let mut guard = held_still_by(HostEvent::Voice);
    guard.event(HostEvent::Voice, AT + 1_000);
    let quiet_ends = AT + 1_000 + RESUME_QUIET_MS;
    assert_eq!(denied(guard.decide(&minimal(Op::Resume), &facts(), quiet_ends - 1)), Reason::TooSoon);
    assert_eq!(paused_of(&guard, quiet_ends - 1), Some(Cause::Voice), "the latest thing is what holds it");
    assert!(guard.decide(&minimal(Op::Resume), &facts(), quiet_ends).is_allowed());
}

#[test]
fn a_question_holds_the_lease_until_it_is_answered() {
    let mut guard = held_still_by(HostEvent::Clarify);
    let long_after = AT + 30_000;
    assert_eq!(denied(guard.decide(&minimal(Op::Resume), &facts(), long_after)), Reason::AwaitingAnswer);
    // Other things that happen do not answer it, and nor does the agent's own pause.
    guard.event(HostEvent::Voice, long_after + 1);
    assert!(guard.decide(&minimal(Op::Pause), &facts(), long_after + 2).is_allowed());
    assert_eq!(denied(guard.decide(&minimal(Op::Resume), &facts(), long_after + 3)), Reason::AwaitingAnswer);
    // The answer lets go, and then it must be quiet as it must be after anything.
    guard.event(HostEvent::Answered, long_after + 10);
    assert_eq!(denied(guard.decide(&minimal(Op::Resume), &facts(), long_after + 11)), Reason::TooSoon);
    assert!(guard.decide(&minimal(Op::Resume), &facts(), long_after + 10 + RESUME_QUIET_MS).is_allowed());
}

#[test]
fn an_answer_to_nothing_holds_nothing() {
    let mut guard = held();
    guard.event(HostEvent::Answered, AT);
    assert_eq!(paused_of(&guard, AT), None);
    assert!(guard.decide(&minimal(Op::Act), &facts(), AT).is_allowed());
}

#[test]
fn the_agent_may_hold_its_own_lease_and_go_on_at_once() {
    let mut guard = held();
    let before = allowed(&mut guard, Op::Act, NOW + 1);
    assert!(guard.decide(&minimal(Op::Pause), &facts(), NOW + 2).is_allowed());
    assert_eq!(paused_of(&guard, NOW + 2), Some(Cause::Agent));
    assert_eq!(denied(guard.decide(&minimal(Op::Act), &facts(), NOW + 2)), Reason::Paused);
    assert_eq!(denied_of(guard.execute(before, &facts(), NOW + 2)), Reason::Paused);
    assert!(guard.decide(&minimal(Op::Resume), &facts(), NOW + 2).is_allowed());
    assert!(guard.decide(&minimal(Op::Act), &facts(), NOW + 2).is_allowed());
}

#[test]
fn a_pause_does_not_change_what_already_holds_the_lease() {
    // The agent cannot make a hold of the person's shorter by asking for one of its own.
    let mut guard = held_still_by(HostEvent::Voice);
    assert!(guard.decide(&minimal(Op::Pause), &facts(), AT + 1).is_allowed());
    assert_eq!(paused_of(&guard, AT + 1), Some(Cause::Voice));
    assert_eq!(denied(guard.decide(&minimal(Op::Resume), &facts(), AT + 1)), Reason::TooSoon);
}

#[test]
fn going_on_looks_at_everything_again() {
    let on = AT + RESUME_QUIET_MS;
    let cases: [(&str, Reason, Facts); 5] = [
        ("another window in front", Reason::NotForeground, host_with(|w| w.foreground = false)),
        ("the elements changed", Reason::StaleGeneration, host_with(|w| w.generation = "gen-2".into())),
        ("the picture changed", Reason::StaleFrame, host_with(|w| w.frame = "frame-2".into())),
        ("another run of the app", Reason::AppChanged, host_with(|w| w.identity = "run-2".into())),
        ("the window is gone", Reason::WindowGone, Facts { window: None, ..facts() }),
    ];
    for (what, reason, host) in cases {
        let mut guard = held_still_by(HostEvent::Voice);
        assert_eq!(denied(guard.decide(&minimal(Op::Resume), &host, on)), reason, "{what}");
        if matches!(reason, Reason::StaleGeneration | Reason::StaleFrame) {
            assert_eq!(paused_of(&guard, on), Some(Cause::Voice), "{what}");
        } else {
            assert_eq!(guard.holder(on), None, "{what}");
        }
    }
    // Nor is it for a Thread that the person does not have open, a window that the lease is not for, or a display.
    let mut guard = held_still_by(HostEvent::Voice);
    let not_open = Facts { selected: Some(OTHER.into()), ..facts() };
    assert_eq!(denied(guard.decide(&minimal(Op::Resume), &not_open, on)), Reason::ThreadNotSelected);
    assert_eq!(guard.holder(on), None);
    let mut guard = held_still_by(HostEvent::Voice);
    let elsewhere = with(minimal(Op::Resume), "window", json!("window-2"));
    let host = host_with(|window| window.id = "window-2".into());
    assert_eq!(denied(guard.decide(&elsewhere, &host, on)), Reason::WrongWindow);
    let display = with(minimal(Op::Resume), "scope", json!("display"));
    assert_eq!(denied(guard.decide(&display, &facts(), on)), Reason::DisplayIsViewOnly);
    assert!(paused_of(&guard, on).is_some());
}

#[test]
fn a_lease_that_is_not_held_still_cannot_be_gone_on_from() {
    assert_eq!(denied(held().decide(&minimal(Op::Resume), &facts(), NOW + 1)), Reason::NotPaused);
}

#[test]
fn a_lease_may_be_given_up_while_it_is_held_still() {
    for (event, _) in HOLDS {
        let mut guard = held_still_by(event);
        let gone = Facts { window: None, ..facts() };
        assert!(guard.decide(&minimal(Op::Stop), &gone, AT + 1).is_allowed(), "{event:?}");
        assert_eq!(guard.holder(AT + 1), None);
    }
}

#[test]
fn a_lease_that_runs_out_while_held_still_is_told_as_that() {
    let mut guard = held_still_by(HostEvent::Voice);
    let end = NOW + TTL;
    assert_eq!(denied(guard.decide(&minimal(Op::Resume), &facts(), end)), Reason::LeaseExpired);
    let mut guard = held_still_by(HostEvent::Voice);
    guard.event(HostEvent::Voice, end);
    assert_eq!(denied(guard.decide(&minimal(Op::Act), &facts(), end)), Reason::LeaseExpired);
    assert_eq!(guard.holder(end), None);
}

#[test]
fn a_lease_that_is_held_still_is_held() {
    let mut guard = held_still_by(HostEvent::Voice);
    assert_eq!(guard.give(Grant { lease: "lease-2".into(), ..grant() }, AT + 1), Err(Reason::LeaseBusy));
}

#[test]
fn a_hold_does_not_go_with_a_lease_to_the_next() {
    let mut guard = held_still_by(HostEvent::Voice);
    assert!(guard.decide(&minimal(Op::Stop), &facts(), AT + 1).is_allowed());
    guard.give(Grant { lease: "lease-2".into(), ..grant() }, AT + 2).expect("the next lease is given");
    let request = with(minimal(Op::Act), "lease", json!("lease-2"));
    assert!(guard.decide(&request, &facts(), AT + 3).is_allowed());
}

#[test]
fn an_event_with_no_lease_flushes_and_holds_nothing_for_the_next() {
    let mut guard = Guard::new();
    let before = guard.epoch;
    for (event, _) in HOLDS {
        guard.event(event, NOW - 1);
    }
    assert!(guard.epoch > before);
    guard.give(grant(), NOW).expect("a lease is given");
    assert_eq!(paused_of(&guard, NOW), None);
    assert!(guard.decide(&minimal(Op::Act), &facts(), NOW + 1).is_allowed());
}

#[test]
fn an_event_is_taken_whatever_the_clock_says() {
    let mut guard = held();
    assert!(guard.decide(&minimal(Op::Act), &facts(), NOW + 5_000).is_allowed());
    guard.event(HostEvent::Voice, NOW);
    assert_eq!(paused_of(&guard, NOW + 5_000), Some(Cause::Voice));
    // It counts from the latest time that the guard has been told, so the quiet is not made shorter by a clock that
    // went back.
    assert_eq!(denied(guard.decide(&minimal(Op::Resume), &facts(), NOW + 5_000)), Reason::TooSoon);
    let on = NOW + 5_000 + RESUME_QUIET_MS;
    assert!(guard.decide(&minimal(Op::Resume), &facts(), on).is_allowed());
}

#[test]
fn an_event_on_a_lease_that_ran_out_ends_it_as_run_out() {
    let mut guard = held();
    guard.event(HostEvent::Voice, NOW + TTL);
    assert_eq!(guard.holder(NOW + TTL), None);
    assert_eq!(denied(guard.decide(&minimal(Op::Act), &facts(), NOW + TTL)), Reason::LeaseExpired);
}

#[test]
fn the_latest_thing_is_what_the_lease_is_held_for() {
    let mut guard = held_still_by(HostEvent::Voice);
    guard.event(HostEvent::Clarify, AT + 10);
    assert_eq!(paused_of(&guard, AT + 10), Some(Cause::Clarify));
}

#[test]
fn escape_once_holds_the_lease_still_and_twice_takes_it_back() {
    let mut guard = held_still_by(HostEvent::Escape);
    assert_eq!(paused_of(&guard, AT), Some(Cause::Escape));
    guard.event(HostEvent::Escape, AT + DOUBLE_ESCAPE_MS);
    assert_eq!(guard.holder(AT + DOUBLE_ESCAPE_MS), None, "two presses in time take the lease back");
    for op in [Op::Act, Op::Replay, Op::Stop, Op::Pause, Op::Resume] {
        let reason = denied(guard.decide(&minimal(op), &facts(), AT + DOUBLE_ESCAPE_MS));
        assert_eq!(reason, Reason::LeaseRevoked, "{}", op.word());
    }
    // A taken lease is not to be given again with the same word.
    assert_eq!(guard.give(grant(), AT + DOUBLE_ESCAPE_MS + 1), Err(Reason::LeaseRetired));
}

#[test]
fn two_presses_that_are_too_far_apart_are_two_holds() {
    let mut guard = held_still_by(HostEvent::Escape);
    guard.event(HostEvent::Escape, AT + DOUBLE_ESCAPE_MS + 1);
    assert_eq!(paused_of(&guard, AT + DOUBLE_ESCAPE_MS + 1), Some(Cause::Escape));
    // The second is the first of the next pair.
    guard.event(HostEvent::Escape, AT + DOUBLE_ESCAPE_MS + 100);
    assert_eq!(guard.holder(AT + DOUBLE_ESCAPE_MS + 100), None);
}

#[test]
fn presses_of_escape_do_not_chain_across_a_revoke_or_a_new_lease() {
    let mut guard = held_still_by(HostEvent::Escape);
    guard.event(HostEvent::Escape, AT + 100);
    assert_eq!(guard.holder(AT + 100), None);
    guard.give(Grant { lease: "lease-2".into(), ..grant() }, AT + 150).expect("the next lease is given");
    guard.event(HostEvent::Escape, AT + 200);
    assert_eq!(paused_of(&guard, AT + 200), Some(Cause::Escape), "a third press is the first of a new pair");
    // The same for a press before a lease is given and one after.
    let mut guard = Guard::new();
    guard.event(HostEvent::Escape, NOW - 10);
    guard.give(grant(), NOW).expect("a lease is given");
    guard.event(HostEvent::Escape, NOW + 10);
    assert!(guard.holder(NOW + 10).is_some_and(|holder| holder.paused == Some(Cause::Escape)));
}

#[test]
fn a_revoked_lease_leaves_no_way_back_but_a_new_yes() {
    let mut guard = held_still_by(HostEvent::Escape);
    guard.event(HostEvent::Escape, AT + 1);
    // Whatever is asked, whoever asks.
    let (request, host) = (with(minimal(Op::Resume), "thread", json!(OTHER)), facts_of(OTHER));
    assert_eq!(denied(guard.decide(&request, &host, AT + 2)), Reason::NoLease);
    for at in [AT + 3, AT + RESUME_QUIET_MS + 10, AT + 30_000] {
        assert_eq!(denied(guard.decide(&minimal(Op::Resume), &facts(), at)), Reason::LeaseRevoked);
    }
    guard.give(Grant { lease: "lease-2".into(), ..grant() }, AT + 30_001).expect("a new yes gives a new lease");
}
