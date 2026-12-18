//! Where an action goes: never to a secret, never to the person's own controls, never to more than one thing.

use super::rig::*;
use super::*;
use serde_json::json;

/// Every kind of action that there is, as a request that works.
fn every_action() -> Vec<(&'static str, Value)> {
    vec![
        ("press", doing(Op::Act, json!("press"))),
        ("click", doing(Op::Act, json!("click"))),
        ("type", doing(Op::Act, json!({ "kind": "type", "text": "hello" }))),
        ("key", doing(Op::Act, keys(&["cmd-s"]))),
        ("scroll", doing(Op::Act, json!({ "kind": "scroll", "lines": 2 }))),
        ("replay", doing(Op::Replay, json!("press"))),
    ]
}

fn protected() -> Target {
    Target { protected: true, ..Target::plain() }
}

fn covered() -> Target {
    Target { reachable: false, ..Target::plain() }
}

#[test]
fn a_plain_element_is_what_the_other_tests_work_on() {
    let plain = Target::plain();
    assert!(plain.reachable && !plain.protected && plain.risk.is_none());
}

#[test]
fn a_secret_is_never_worked_on_whatever_the_action() {
    for (what, request) in every_action() {
        let mut guard = held_long();
        assert_eq!(denied(guard.decide(&request, &found(protected()), NOW + 1)), Reason::ProtectedInput, "{what}");
        assert_eq!(guard.pending(NOW + 1), None, "{what}: nothing is asked about it");
    }
}

#[test]
fn a_secret_that_can_also_send_is_refused_and_not_asked_about() {
    let target = Target { risk: Some(Risk::Send), ..protected() };
    let mut guard = held_long();
    assert_eq!(denied(guard.decide(&sends(), &found(target), NOW + 1)), Reason::ProtectedInput);
    assert_eq!(guard.pending(NOW + 1), None);
}

#[test]
fn a_yes_does_not_reach_a_secret() {
    let (mut guard, after) = approved(&sends(), NOW + 1);
    assert_eq!(denied(guard.decide(&sends(), &found(protected()), after)), Reason::ProtectedInput);
    // Nor when it is only found out at the moment of the doing.
    let Verdict::Allow(permit) = guard.decide(&sends(), &facts(), after) else { panic!("allowed after a yes") };
    assert_eq!(denied_of(guard.execute(permit, &found(protected()), after + 1)), Reason::ProtectedInput);
}

#[test]
fn a_secret_is_not_pointed_at() {
    let mut guard = held();
    assert_eq!(denied(guard.decide(&minimal(Op::Show), &found(protected()), NOW + 1)), Reason::ProtectedInput);
}

#[test]
fn an_element_out_of_reach_is_not_worked_on_or_pointed_at() {
    for (what, request) in every_action() {
        let reason = denied(held().decide(&request, &found(covered()), NOW + 1));
        assert_eq!(reason, Reason::TargetCovered, "{what}");
    }
    assert_eq!(denied(held().decide(&minimal(Op::Show), &found(covered()), NOW + 1)), Reason::TargetCovered);
}

#[test]
fn a_secret_that_is_also_out_of_reach_is_told_as_a_secret() {
    let target = Target { reachable: false, ..protected() };
    assert_eq!(denied(held().decide(&minimal(Op::Act), &found(target), NOW + 1)), Reason::ProtectedInput);
}

#[test]
fn more_than_one_thing_is_not_one_of_them() {
    for lookup in [Lookup::Several(2), Lookup::Several(3), Lookup::Several(0), Lookup::Several(usize::MAX)] {
        let host = Facts { lookup: lookup.clone(), ..facts() };
        for (what, request) in every_action() {
            assert_eq!(denied(held().decide(&request, &host, NOW + 1)), Reason::AmbiguousTarget, "{what} {lookup:?}");
        }
        assert_eq!(denied(held().decide(&minimal(Op::Show), &host, NOW + 1)), Reason::AmbiguousTarget, "{lookup:?}");
    }
}

#[test]
fn nothing_found_is_not_a_target() {
    let host = Facts { lookup: Lookup::Nothing, ..facts() };
    for (what, request) in every_action() {
        assert_eq!(denied(held().decide(&request, &host, NOW + 1)), Reason::TargetNotFound, "{what}");
    }
    assert_eq!(denied(held().decide(&minimal(Op::Show), &host, NOW + 1)), Reason::TargetNotFound);
    assert_eq!(Lookup::default(), Lookup::Nothing, "a host that has not looked has found nothing");
}

#[test]
fn what_is_found_is_checked_again_when_the_thing_is_done() {
    let changes = [
        ("a secret", found(protected()), Reason::ProtectedInput),
        ("out of reach", found(covered()), Reason::TargetCovered),
        ("two things", Facts { lookup: Lookup::Several(2), ..facts() }, Reason::AmbiguousTarget),
        ("nothing", Facts { lookup: Lookup::Nothing, ..facts() }, Reason::TargetNotFound),
    ];
    for (what, host, reason) in changes {
        let mut guard = held();
        let permit = allowed(&mut guard, Op::Act, NOW + 1);
        assert_eq!(denied_of(guard.execute(permit, &host, NOW + 2)), reason, "{what}");
    }
}

#[test]
fn the_apps_own_windows_are_not_looked_at_or_worked_in() {
    let host = host_with(|window| window.own = true);
    for op in [Op::Preview, Op::Show, Op::Act, Op::Replay] {
        assert_eq!(denied(held().decide(&minimal(op), &host, NOW + 1)), Reason::OwnWindow, "{}", op.word());
    }
    let mut guard = held_still_by(HostEvent::Manual);
    let on = AT + RESUME_QUIET_MS;
    assert_eq!(denied(guard.decide(&minimal(Op::Resume), &host, on)), Reason::OwnWindow);
}

#[test]
fn a_lease_for_one_of_the_apps_own_windows_is_no_way_in() {
    // Were the host to give a lease for the window of its own questions, the agent still could not answer them.
    let mut guard = Guard::new();
    guard.give(Grant { window: "card-1".into(), ..grant() }, NOW).expect("the lease is given");
    let request = with(minimal(Op::Act), "window", json!("card-1"));
    let host = host_with(|window| {
        window.id = "card-1".into();
        window.own = true;
    });
    assert_eq!(denied(guard.decide(&request, &host, NOW + 1)), Reason::OwnWindow);
}

#[test]
fn a_window_that_holds_secrets_is_not_looked_at_or_worked_in() {
    let host = host_with(|window| window.protected = true);
    for op in [Op::Preview, Op::Show, Op::Act, Op::Replay] {
        assert_eq!(denied(held().decide(&minimal(op), &host, NOW + 1)), Reason::ProtectedInput, "{}", op.word());
    }
}

#[test]
fn the_apps_own_window_is_told_before_anything_else_about_it() {
    let host = Facts {
        window: Some(WindowFacts { own: true, protected: true, foreground: false, identity: "run-2".into(), ..seen() }),
        lookup: Lookup::Several(2),
        ..facts()
    };
    assert_eq!(denied(held().decide(&minimal(Op::Act), &host, NOW + 1)), Reason::OwnWindow);
}

#[test]
fn a_window_is_checked_again_for_what_it_is_when_the_thing_is_done() {
    let changes = [
        (WindowFacts { own: true, ..seen() }, Reason::OwnWindow),
        (WindowFacts { protected: true, ..seen() }, Reason::ProtectedInput),
    ];
    for (window, reason) in changes {
        let mut guard = held();
        let permit = allowed(&mut guard, Op::Act, NOW + 1);
        let host = Facts { window: Some(window), ..facts() };
        assert_eq!(denied_of(guard.execute(permit, &host, NOW + 2)), reason);
    }
}

#[test]
fn keys_and_text_are_refused_while_the_keyboard_is_protected_and_the_rest_is_not() {
    let host = Facts { protected_input: true, ..facts() };
    for (what, request) in every_action() {
        let mut guard = held();
        let verdict = guard.decide(&request, &host, NOW + 1);
        if matches!(what, "type" | "key") {
            assert_eq!(denied(verdict), Reason::ProtectedInput, "{what}");
        } else {
            assert!(verdict.is_allowed(), "{what}");
        }
    }
}

#[test]
fn a_keyboard_that_turns_protected_before_the_thing_is_done_stops_the_keys() {
    let mut guard = held();
    let typing = doing(Op::Act, json!({ "kind": "type", "text": "hello" }));
    let Verdict::Allow(permit) = guard.decide(&typing, &facts(), NOW + 1) else { panic!("allowed") };
    let host = Facts { protected_input: true, ..facts() };
    assert_eq!(denied_of(guard.execute(permit, &host, NOW + 2)), Reason::ProtectedInput);
}

#[test]
fn a_looking_is_not_stopped_by_a_protected_keyboard() {
    let host = Facts { protected_input: true, ..facts() };
    for op in [Op::Preview, Op::Show] {
        assert!(held().decide(&minimal(op), &host, NOW + 1).is_allowed(), "{}", op.word());
    }
}

#[test]
fn a_display_is_looked_at_and_has_no_element() {
    // A display is a view of everything, and there is no one element in it to find or to refuse.
    let request = ["window", "generation", "frame"].iter().fold(minimal(Op::Show), |sent, key| without(sent, key));
    let request = with(request, "scope", json!("display"));
    let host = Facts { lookup: Lookup::Nothing, window: None, ..facts() };
    assert!(held().decide(&request, &host, NOW + 1).is_allowed());
}

#[test]
fn what_the_host_leaves_out_is_the_least() {
    let host = Facts { thread: Some(THREAD.into()), ..Facts::default() };
    for (what, request) in every_action() {
        let reason = denied(held().decide(&request, &host, NOW + 1));
        assert_eq!(reason, Reason::BotPreparesOnly, "{what}: until the host says it is an agent it is a bot");
    }
    let host = Facts { caller: Caller::Agent, ..host };
    for (what, request) in every_action() {
        let reason = denied(held().decide(&request, &host, NOW + 1));
        assert_eq!(reason, Reason::ThreadNotSelected, "{what}: no Thread is open, and so on down the list");
    }
    assert!(!Facts::default().protected_input);
    assert_eq!(Facts::default().lookup, Lookup::Nothing);
}
