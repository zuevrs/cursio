//! What can not be taken back: a fresh yes of the person, on the screen, for that one thing, used once.

use super::rig::*;
use super::*;
use serde_json::json;

fn risk_of_action(action: Value) -> Option<Risk> {
    let request = Request::parse(&doing(Op::Act, action)).expect("the request is read");
    request.action().and_then(Action::risk)
}

#[test]
fn what_can_not_be_taken_back_is_known_by_what_it_is() {
    let send = [
        keys(&["cmd-return"]),
        keys(&["return"]),
        keys(&["enter"]),
        keys(&["Return"]),
        keys(&["ctrl-enter"]),
        keys(&["shift-return"]),
        keys(&["ctrl-j"]),
        keys(&["ctrl+m"]),
        keys(&["tab", "cmd-return"]),
        json!({ "kind": "type", "text": "hello\n" }),
        json!({ "kind": "type", "text": "one\r\ntwo" }),
    ];
    let delete = [
        keys(&["cmd-backspace"]),
        keys(&["alt-delete"]),
        keys(&["cmd-delete"]),
        keys(&["ctrl+backspace"]),
        keys(&["forwarddelete"]),
        keys(&["del"]),
        keys(&["delete"]),
        keys(&["shift-delete"]),
        keys(&["cmd-bs"]),
        keys(&["cmd-backspace", "return"]),
    ];
    let plain = [
        json!("press"),
        json!("click"),
        json!({ "kind": "scroll", "lines": 3 }),
        json!({ "kind": "type", "text": "hello" }),
        json!({ "kind": "type", "text": "a\tb" }),
        keys(&["cmd-s"]),
        keys(&["tab"]),
        keys(&["escape"]),
        keys(&["up"]),
        keys(&["backspace"]),
        keys(&["bs"]),
        keys(&["space"]),
        keys(&["a"]),
        keys(&["j"]),
        keys(&["cmd-j"]),
        keys(&["f5"]),
        keys(&["pagedown"]),
        keys(&["f20"]),
    ];
    for action in send {
        assert_eq!(risk_of_action(action.clone()), Some(Risk::Send), "{action}");
    }
    for action in delete {
        assert_eq!(risk_of_action(action.clone()), Some(Risk::Delete), "{action}");
    }
    for action in plain {
        assert_eq!(risk_of_action(action.clone()), None, "{action}");
    }
}

#[test]
fn the_risks_are_ordered_from_the_lighter_to_the_graver() {
    assert!(Risk::Send < Risk::Delete && Risk::Delete < Risk::Permission);
    let words = [Risk::Send, Risk::Delete, Risk::Permission].map(Risk::word);
    assert_eq!(words, ["send", "delete", "permission"]);
}

#[test]
fn what_can_not_be_taken_back_asks_the_person_first() {
    let cases = [
        ("an action that sends", sends(), facts(), Risk::Send),
        ("an element that sends", minimal(Op::Act), finding(Some(Risk::Send)), Risk::Send),
        ("an element that deletes", minimal(Op::Act), finding(Some(Risk::Delete)), Risk::Delete),
        ("an element that allows", minimal(Op::Act), finding(Some(Risk::Permission)), Risk::Permission),
        ("a prompt that asks to allow", minimal(Op::Act), host_with(|window| window.prompt = true), Risk::Permission),
        ("keys that delete", doing(Op::Act, keys(&["cmd-backspace"])), facts(), Risk::Delete),
    ];
    for (what, request, host, risk) in cases {
        let mut guard = held_long();
        assert_eq!(denied(guard.decide(&request, &host, NOW + 1)), Reason::ApprovalNeeded, "{what}");
        let pending = guard.pending(NOW + 1).unwrap_or_else(|| panic!("{what}: no question is open"));
        assert_eq!((pending.risk, pending.thread.as_str(), pending.window.as_str()), (risk, THREAD, WINDOW), "{what}");
        assert_eq!(pending.expires_at, NOW + 1 + ASK_MS, "{what}");
        assert!(pending.id > 0, "{what}");
    }
}

#[test]
fn the_gravest_of_what_is_known_is_what_is_asked() {
    let mut guard = held_long();
    let host = Facts { window: Some(WindowFacts { prompt: true, ..seen() }), ..finding(Some(Risk::Delete)) };
    assert_eq!(denied(guard.decide(&sends(), &host, NOW + 1)), Reason::ApprovalNeeded);
    assert_eq!(guard.pending(NOW + 1).map(|pending| pending.risk), Some(Risk::Permission));
    let mut guard = held_long();
    assert_eq!(denied(guard.decide(&sends(), &finding(Some(Risk::Delete)), NOW + 1)), Reason::ApprovalNeeded);
    assert_eq!(guard.pending(NOW + 1).map(|pending| pending.risk), Some(Risk::Delete));
}

#[test]
fn the_question_tells_what_is_asked() {
    let request = with(sends(), "selector", json!({ "role": "button", "label": "Send" }));
    let (_, pending) = asked(&request, NOW + 1);
    assert_eq!(pending.action, Action::Key { keys: vec!["cmd-return".into()] });
    assert_eq!(pending.selector, json!({ "role": "button", "label": "Send" }));
    assert!(!format!("{pending:?}").contains(LEASE), "the lease is not shown");
}

#[test]
fn a_yes_lets_the_one_thing_be_done_once() {
    let (mut guard, after) = approved(&sends(), NOW + 1);
    let Verdict::Allow(permit) = guard.decide(&sends(), &facts(), after) else { panic!("allowed after a yes") };
    assert!(guard.execute(permit, &facts(), after + 1).is_ok());
    // The yes is used up. The same thing again is asked again, as a new question.
    let first = guard.pending(after + 1).map(|pending| pending.id);
    assert_eq!(first, None);
    assert_eq!(denied(guard.decide(&sends(), &facts(), after + 2)), Reason::ApprovalNeeded);
    let again = guard.pending(after + 2).expect("a new question is open");
    assert!(again.id > 1);
}

#[test]
fn one_yes_is_one_doing_even_with_two_permits() {
    let (mut guard, after) = approved(&sends(), NOW + 1);
    let Verdict::Allow(first) = guard.decide(&sends(), &facts(), after) else { panic!("allowed after a yes") };
    let Verdict::Allow(second) = guard.decide(&sends(), &facts(), after) else { panic!("allowed after a yes") };
    assert!(guard.execute(first, &facts(), after + 1).is_ok());
    assert_eq!(denied_of(guard.execute(second, &facts(), after + 1)), Reason::ApprovalNeeded);
}

#[test]
fn a_replay_of_what_can_not_be_taken_back_asks_too() {
    let request = doing(Op::Replay, keys(&["cmd-return"]));
    let (mut guard, after) = approved(&request, NOW + 1);
    let Verdict::Allow(permit) = guard.decide(&request, &facts(), after) else { panic!("allowed after a yes") };
    assert!(guard.execute(permit, &facts(), after + 1).is_ok());
}

#[test]
fn only_a_click_on_the_screen_says_yes() {
    let (mut guard, pending) = asked(&sends(), NOW + 1);
    for channel in [Channel::Voice, Channel::Remote] {
        assert_eq!(guard.approve(pending.id, channel, NOW + 2), Err(Reason::NotOnScreen));
        assert_eq!(guard.pending(NOW + 2).map(|open| open.id), Some(pending.id), "the question is still open");
    }
    assert_eq!(denied(guard.decide(&sends(), &facts(), NOW + 3)), Reason::ApprovalNeeded);
    guard.approve(pending.id, Channel::Screen, NOW + 4).expect("the person says yes on the screen");
    assert!(guard.decide(&sends(), &facts(), NOW + 5).is_allowed());
}

#[test]
fn a_yes_needs_a_question_that_is_open() {
    let mut guard = held_long();
    for id in [0, 1, 2, u64::MAX] {
        assert_eq!(guard.approve(id, Channel::Screen, NOW + 1), Err(Reason::NoAsk), "{id}");
    }
    let (mut guard, pending) = asked(&sends(), NOW + 1);
    for id in [0, pending.id + 1, pending.id.wrapping_sub(1), u64::MAX] {
        assert_eq!(guard.approve(id, Channel::Screen, NOW + 2), Err(Reason::NoAsk), "{id}");
        assert!(guard.pending(NOW + 2).is_some(), "a wrong number does not close the question");
    }
    guard.approve(pending.id, Channel::Screen, NOW + 3).expect("the person says yes");
    assert_eq!(guard.approve(pending.id, Channel::Screen, NOW + 4), Err(Reason::NoAsk), "a yes is said once");
}

#[test]
fn nothing_can_be_allowed_before_it_is_asked() {
    // A yes that comes first has nothing to be a yes to, and what is asked later is asked anew.
    let mut guard = held_long();
    assert_eq!(guard.approve(1, Channel::Screen, NOW + 1), Err(Reason::NoAsk));
    assert_eq!(denied(guard.decide(&sends(), &facts(), NOW + 2)), Reason::ApprovalNeeded);
}

#[test]
fn the_same_thing_asked_again_is_the_same_question() {
    let (mut guard, pending) = asked(&sends(), NOW + 1);
    for at in [NOW + 2, NOW + 1_000, NOW + ASK_MS - 1] {
        assert_eq!(denied(guard.decide(&sends(), &facts(), at)), Reason::ApprovalNeeded);
        assert_eq!(guard.pending(at), Some(pending.clone()), "the number and the time of the question do not move");
    }
    // Another thing asked is another question, and the person is shown that one.
    let other = doing(Op::Act, keys(&["return"]));
    assert_eq!(denied(guard.decide(&other, &facts(), NOW + ASK_MS)), Reason::ApprovalNeeded);
    let now_open = guard.pending(NOW + ASK_MS).expect("a question is open");
    assert!(now_open.id > pending.id);
    assert_eq!(guard.approve(pending.id, Channel::Screen, NOW + ASK_MS + 1), Err(Reason::NoAsk));
}

#[test]
fn a_yes_is_good_for_a_moment() {
    let (mut guard, after) = approved(&sends(), NOW + 1);
    let said = after - 1;
    assert!(guard.decide(&sends(), &facts(), said + APPROVAL_MS - 1).is_allowed());
    assert_eq!(denied(guard.decide(&sends(), &facts(), said + APPROVAL_MS)), Reason::ApprovalNeeded);
}

#[test]
fn a_yes_that_waits_too_long_is_not_used_when_the_thing_is_done() {
    let (mut guard, after) = approved(&sends(), NOW + 1);
    let said = after - 1;
    let late = said + APPROVAL_MS - 1;
    let Verdict::Allow(permit) = guard.decide(&sends(), &facts(), late) else { panic!("allowed in time") };
    assert_eq!(denied_of(guard.execute(permit, &facts(), said + APPROVAL_MS)), Reason::ApprovalNeeded);
}

#[test]
fn a_question_is_open_for_a_while_and_no_longer() {
    let (mut guard, pending) = asked(&sends(), NOW + 1);
    assert!(guard.pending(NOW + ASK_MS).is_some());
    assert_eq!(guard.pending(NOW + 1 + ASK_MS), None);
    assert_eq!(guard.approve(pending.id, Channel::Screen, NOW + 1 + ASK_MS), Err(Reason::AskExpired));
    assert_eq!(guard.approve(pending.id, Channel::Screen, NOW + 2 + ASK_MS), Err(Reason::NoAsk), "it is gone");
    // The thing asked again after that is a new question.
    assert_eq!(denied(guard.decide(&sends(), &facts(), NOW + 3 + ASK_MS)), Reason::ApprovalNeeded);
    assert!(guard.pending(NOW + 3 + ASK_MS).is_some_and(|open| open.id > pending.id));
}

#[test]
fn a_question_that_is_open_for_the_last_moment_can_still_be_said_yes_to() {
    let (mut guard, pending) = asked(&sends(), NOW + 1);
    guard.approve(pending.id, Channel::Screen, NOW + ASK_MS).expect("the last moment");
}

#[test]
fn a_yes_is_for_that_one_thing_and_not_another() {
    let others = [
        ("another element", with(sends(), "selector", json!("ref-4"))),
        ("other keys", doing(Op::Act, keys(&["return"]))),
        ("other text", doing(Op::Act, json!({ "kind": "type", "text": "go\n" }))),
        ("a replay of it", doing(Op::Replay, keys(&["cmd-return"]))),
    ];
    for (what, other) in others {
        let (mut guard, after) = approved(&sends(), NOW + 1);
        assert_eq!(denied(guard.decide(&other, &facts(), after)), Reason::ApprovalNeeded, "{what}");
        assert!(guard.pending(after).is_some_and(|open| open.id > 1), "{what}: it is asked as a question of its own");
        // What was said yes to is still good, because nothing else used it up.
        assert!(guard.decide(&sends(), &facts(), after + 1).is_allowed(), "{what}");
    }
}

#[test]
fn a_yes_is_not_for_a_graver_thing_than_was_asked() {
    let request = minimal(Op::Act);
    let mut guard = held_long();
    assert_eq!(denied(guard.decide(&request, &finding(Some(Risk::Send)), NOW + 1)), Reason::ApprovalNeeded);
    let pending = guard.pending(NOW + 1).expect("a question is open");
    guard.approve(pending.id, Channel::Screen, NOW + 2).expect("the person says yes to a send");
    for graver in [Risk::Delete, Risk::Permission] {
        let reason = denied(guard.decide(&request, &finding(Some(graver)), NOW + 3));
        assert_eq!(reason, Reason::ApprovalNeeded, "{graver:?}");
    }
    // The yes that was given is still there for what it was given to.
    assert!(guard.decide(&request, &finding(Some(Risk::Send)), NOW + 4).is_allowed());
}

#[test]
fn a_no_is_remembered_for_a_while() {
    let (mut guard, pending) = asked(&sends(), NOW + 1);
    guard.dismiss(pending.id, NOW + 2);
    assert_eq!(guard.pending(NOW + 2), None);
    assert_eq!(guard.approve(pending.id, Channel::Screen, NOW + 3), Err(Reason::NoAsk));
    for at in [NOW + 3, NOW + 1_000, NOW + 2 + REFUSED_MS - 1] {
        assert_eq!(denied(guard.decide(&sends(), &facts(), at)), Reason::AskRefused, "at {at}");
        assert_eq!(guard.pending(at), None, "a refused thing is not asked again");
    }
    assert_eq!(denied(guard.decide(&sends(), &facts(), NOW + 2 + REFUSED_MS)), Reason::ApprovalNeeded);
    assert!(guard.pending(NOW + 2 + REFUSED_MS).is_some());
}

#[test]
fn a_no_is_for_that_thing_and_for_that_question() {
    let (mut guard, pending) = asked(&sends(), NOW + 1);
    guard.dismiss(pending.id + 1, NOW + 2);
    assert_eq!(guard.pending(NOW + 2).map(|open| open.id), Some(pending.id), "a wrong number is no no");
    guard.dismiss(pending.id, NOW + 3);
    let other = doing(Op::Act, keys(&["return"]));
    assert_eq!(denied(guard.decide(&other, &facts(), NOW + 4)), Reason::ApprovalNeeded, "another thing is asked");
}

#[test]
fn what_holds_the_lease_still_closes_the_question_and_spends_the_yes() {
    for event in [HostEvent::Manual, HostEvent::Foreground, HostEvent::Voice, HostEvent::Escape] {
        let (mut guard, pending) = asked(&sends(), NOW + 1);
        guard.event(event, NOW + 2);
        assert_eq!(guard.pending(NOW + 2), None, "{event:?}");
        assert_eq!(guard.approve(pending.id, Channel::Screen, NOW + 3), Err(Reason::NoAsk), "{event:?}");

        let (mut guard, after) = approved(&sends(), NOW + 1);
        guard.event(event, after);
        let on = after + RESUME_QUIET_MS;
        if matches!(event, HostEvent::Manual | HostEvent::Foreground) {
            assert_eq!(denied(guard.decide(&minimal(Op::Resume), &facts(), on)), Reason::LeaseRevoked);
            continue;
        }
        assert!(guard.decide(&minimal(Op::Resume), &facts(), on).is_allowed(), "{event:?}");
        assert_eq!(denied(guard.decide(&sends(), &facts(), on)), Reason::ApprovalNeeded, "{event:?}");
    }
}

#[test]
fn a_pause_of_the_agent_closes_the_question_too() {
    let (mut guard, after) = approved(&sends(), NOW + 1);
    assert!(guard.decide(&minimal(Op::Pause), &facts(), after).is_allowed());
    assert!(guard.decide(&minimal(Op::Resume), &facts(), after).is_allowed());
    assert_eq!(denied(guard.decide(&sends(), &facts(), after)), Reason::ApprovalNeeded);
}

#[test]
fn a_yes_does_not_go_with_a_lease_to_the_next() {
    let (mut guard, after) = approved(&sends(), NOW + 1);
    assert!(guard.decide(&minimal(Op::Stop), &facts(), after).is_allowed());
    guard.give(Grant { lease: "lease-2".into(), ..grant() }, after + 1).expect("the next lease is given");
    let request = with(sends(), "lease", json!("lease-2"));
    assert_eq!(denied(guard.decide(&request, &facts(), after + 2)), Reason::ApprovalNeeded);
    assert!(guard.pending(after + 2).is_some());
}

#[test]
fn a_lease_that_runs_out_takes_the_question_with_it() {
    let mut guard = held();
    assert_eq!(denied(guard.decide(&sends(), &facts(), NOW + 1)), Reason::ApprovalNeeded);
    let pending = guard.pending(NOW + 1).expect("a question is open");
    assert_eq!(guard.approve(pending.id, Channel::Screen, NOW + TTL), Err(Reason::NoAsk));
    assert_eq!(guard.holder(NOW + TTL), None);
}

#[test]
fn nothing_is_asked_of_a_request_that_is_refused_for_another_reason() {
    let cases = [
        ("a stale generation", with(sends(), "generation", json!("gen-0")), facts(), Reason::StaleGeneration),
        ("a stale picture", with(sends(), "frame", json!("frame-0")), facts(), Reason::StaleFrame),
        ("a word that is not the lease", with(sends(), "lease", json!("lease-2")), facts(), Reason::LeaseMismatch),
        ("a window not in front", sends(), host_with(|window| window.foreground = false), Reason::NotForeground),
        ("a Thread not open", sends(), Facts { selected: None, ..facts() }, Reason::ThreadNotSelected),
        ("nothing found", sends(), Facts { lookup: Lookup::Nothing, ..facts() }, Reason::TargetNotFound),
        ("more than one found", sends(), Facts { lookup: Lookup::Several(2), ..facts() }, Reason::AmbiguousTarget),
    ];
    for (what, request, host, reason) in cases {
        let mut guard = held_long();
        assert_eq!(denied(guard.decide(&request, &host, NOW + 1)), reason, "{what}");
        assert_eq!(guard.pending(NOW + 1), None, "{what}: nothing is asked");
    }
    let mut guard = held_still_by(HostEvent::Voice);
    assert_eq!(denied(guard.decide(&sends(), &facts(), AT + 1)), Reason::Paused);
    assert_eq!(guard.pending(AT + 1), None);
}

#[test]
fn a_target_that_is_not_one_thing_is_not_acted_on() {
    for lookup in [Lookup::Nothing, Lookup::Several(2), Lookup::Several(0), Lookup::Several(usize::MAX)] {
        let reason = denied(held().decide(&minimal(Op::Act), &Facts { lookup: lookup.clone(), ..facts() }, NOW + 1));
        let expected = if lookup == Lookup::Nothing { Reason::TargetNotFound } else { Reason::AmbiguousTarget };
        assert_eq!(reason, expected, "{lookup:?}");
    }
    assert_eq!(denied(held().decide(&minimal(Op::Act), &Facts::default(), NOW + 1)), Reason::NoThread);
}

#[test]
fn nothing_is_asked_of_a_look_or_of_work_that_can_be_taken_back() {
    let mut guard = held_long();
    let mut at = NOW + 1;
    for request in [
        minimal(Op::Preview),
        minimal(Op::Show),
        minimal(Op::Act),
        doing(Op::Act, json!("click")),
        doing(Op::Act, json!({ "kind": "scroll", "lines": -4 })),
        doing(Op::Act, json!({ "kind": "type", "text": "hello" })),
        doing(Op::Act, keys(&["cmd-s", "tab", "backspace"])),
    ] {
        at += 1;
        assert!(guard.decide(&request, &facts(), at).is_allowed(), "{request}");
        assert_eq!(guard.pending(at), None, "{request}");
    }
}

#[test]
fn the_risk_is_known_again_when_the_thing_is_done() {
    // It was a plain press when it was allowed, and by the time it is done the host knows the element sends.
    let mut guard = held_long();
    let permit = allowed(&mut guard, Op::Act, NOW + 1);
    assert_eq!(denied_of(guard.execute(permit, &finding(Some(Risk::Send)), NOW + 2)), Reason::ApprovalNeeded);
}

#[test]
fn a_prompt_window_is_a_permission_whatever_is_done_in_it() {
    for request in [minimal(Op::Act), doing(Op::Act, json!("click")), doing(Op::Act, keys(&["tab"])), sends()] {
        let mut guard = held_long();
        let host = host_with(|window| window.prompt = true);
        assert_eq!(denied(guard.decide(&request, &host, NOW + 1)), Reason::ApprovalNeeded, "{request}");
        assert_eq!(guard.pending(NOW + 1).map(|open| open.risk), Some(Risk::Permission), "{request}");
    }
}
