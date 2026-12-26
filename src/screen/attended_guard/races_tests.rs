//! Races, replays and revokes: what a person, the screen and an agent can do to one another in the gap between an
//! answer and the doing, and what an agent that keeps what it was told can do with it later.

use super::rig::*;
use super::*;
use serde_json::json;

const EVERY_EVENT: [HostEvent; 8] = [
    HostEvent::Manual,
    HostEvent::Foreground,
    HostEvent::Voice,
    HostEvent::Clarify,
    HostEvent::Answered,
    HostEvent::ThreadChanged,
    HostEvent::Locked,
    HostEvent::Escape,
];

/// What the host sees after something changed, and the time (after `NOW`) when the agent asks again.
type Change = fn(&mut Guard) -> Facts;

/// Each change that the screen, the person or the agent can make to what a request saw, with the time that it is asked
/// again and the word of the refusal.
fn changes() -> [(&'static str, Change, Millis, Reason); 10] {
    [
        (
            "the elements changed",
            |_| host_with(|window| window.generation = "gen-2".into()),
            1,
            Reason::StaleGeneration,
        ),
        ("the picture changed", |_| host_with(|window| window.frame = "frame-2".into()), 1, Reason::StaleFrame),
        ("the app started again", |_| host_with(|window| window.identity = "run-2".into()), 1, Reason::AppChanged),
        (
            "another window came to the front",
            |_| host_with(|window| window.foreground = false),
            1,
            Reason::NotForeground,
        ),
        ("the window went", |_| Facts { window: None, ..facts() }, 1, Reason::WindowGone),
        (
            "the person opened another Thread",
            |_| Facts { selected: Some(OTHER.into()), ..facts() },
            1,
            Reason::ThreadNotSelected,
        ),
        ("the window turned out to be the app's own", |_| host_with(|window| window.own = true), 1, Reason::OwnWindow),
        (
            "there are two such elements now",
            |_| Facts { lookup: Lookup::Several(2), ..facts() },
            1,
            Reason::AmbiguousTarget,
        ),
        (
            "the agent gave the lease up",
            |guard| {
                allowed(guard, Op::Stop, NOW + 2);
                facts()
            },
            3,
            Reason::LeaseEnded,
        ),
        (
            "the person took the lease back",
            |guard| {
                guard.event(HostEvent::Escape, NOW + 2);
                guard.event(HostEvent::Escape, NOW + 3);
                facts()
            },
            4,
            Reason::LeaseRevoked,
        ),
    ]
}

#[test]
fn delivery_of_the_first_action_does_not_clear_the_second_after_a_change() {
    for event in [HostEvent::Manual, HostEvent::Foreground] {
        let mut guard = held();
        let first = allowed(&mut guard, Op::Act, NOW);
        let second = allowed(&mut guard, Op::Act, NOW);
        let step = guard.execute(first, &facts(), NOW).unwrap();
        guard.delivered(step);
        guard.event(event, NOW + 1);
        assert_eq!(denied_of(guard.execute(second, &facts(), NOW + 2)), Reason::Paused);
        allowed(&mut guard, Op::Resume, NOW + 2 + RESUME_QUIET_MS);
        allowed(&mut guard, Op::Act, NOW + 3 + RESUME_QUIET_MS);
    }
    for (what, change, at, reason) in changes() {
        let mut guard = held();
        let first = allowed(&mut guard, Op::Act, NOW);
        let second = allowed(&mut guard, Op::Act, NOW);
        let step = guard.execute(first, &facts(), NOW).expect("first action still current");
        guard.delivered(step);
        let host = change(&mut guard);
        assert_eq!(denied_of(guard.execute(second, &host, NOW + at)), reason, "{what}");
    }
}

#[test]
fn every_event_between_the_answer_and_the_doing_voids_the_permit() {
    for event in EVERY_EVENT {
        let mut guard = held();
        let permit = allowed(&mut guard, Op::Act, NOW + 1);
        guard.event(event, NOW + 2);
        // What holds the lease still is told as that, and an answer, which only lets go, as a flush.
        let want = if event == HostEvent::Answered { Reason::Flushed } else { Reason::Paused };
        assert_eq!(denied_of(guard.execute(permit, &facts(), NOW + 3)), want, "{event:?}");
    }
}

#[test]
fn every_event_voids_the_permit_of_a_look_too() {
    for event in EVERY_EVENT {
        for op in [Op::Preview, Op::Show] {
            let mut guard = held();
            let permit = allowed(&mut guard, op, NOW + 1);
            guard.event(event, NOW + 2);
            assert_eq!(denied_of(guard.execute(permit, &facts(), NOW + 3)), Reason::Flushed, "{event:?} {}", op.word());
        }
    }
}

#[test]
fn an_agent_that_pauses_voids_what_it_was_allowed_before() {
    let mut guard = held();
    let permit = allowed(&mut guard, Op::Act, NOW + 1);
    allowed(&mut guard, Op::Pause, NOW + 2);
    assert_eq!(denied_of(guard.execute(permit, &facts(), NOW + 3)), Reason::Paused);
    let mut guard = held();
    let permit = allowed(&mut guard, Op::Act, NOW + 1);
    allowed(&mut guard, Op::Stop, NOW + 2);
    assert_eq!(denied_of(guard.execute(permit, &facts(), NOW + 3)), Reason::LeaseEnded);
}

#[test]
fn a_captured_request_is_refused_again_after_each_change_of_what_it_saw() {
    for (what, change, at, reason) in changes() {
        let mut guard = held();
        let captured = minimal(Op::Act);
        assert!(guard.decide(&captured, &facts(), NOW + 1).is_allowed(), "{what}: it was allowed once");
        let host = change(&mut guard);
        assert_eq!(denied(guard.decide(&captured, &host, NOW + at)), reason, "{what}");
    }
}

#[test]
fn a_permit_is_refused_after_each_change_of_what_it_saw() {
    for (what, change, at, reason) in changes() {
        let mut guard = held();
        let permit = allowed(&mut guard, Op::Act, NOW + 1);
        let host = change(&mut guard);
        assert_eq!(denied_of(guard.execute(permit, &host, NOW + at)), reason, "{what}");
    }
}

#[test]
fn a_captured_request_is_refused_when_the_time_of_the_lease_is_over() {
    let mut guard = held();
    let captured = minimal(Op::Act);
    assert!(guard.decide(&captured, &facts(), NOW + 1).is_allowed());
    assert!(guard.decide(&captured, &facts(), NOW + TTL - 1).is_allowed(), "up to the last moment it is good");
    assert_eq!(denied(guard.decide(&captured, &facts(), NOW + TTL)), Reason::LeaseExpired);
    assert_eq!(denied(guard.decide(&captured, &facts(), NOW + TTL + 1_000_000)), Reason::LeaseExpired);
}

#[test]
fn a_lease_that_runs_out_between_the_answer_and_the_doing_is_not_used() {
    let mut guard = Guard::new();
    guard.give(Grant { ttl: 2_000, ..grant() }, NOW).expect("the lease is given");
    let permit = allowed(&mut guard, Op::Act, NOW + 1_998);
    assert_eq!(denied_of(guard.execute(permit, &facts(), NOW + 2_000)), Reason::LeaseExpired);
    let mut guard = Guard::new();
    guard.give(Grant { ttl: 2_000, ..grant() }, NOW).expect("the lease is given");
    let permit = allowed(&mut guard, Op::Act, NOW + 1_997);
    guard.execute(permit, &facts(), NOW + 1_999).expect("the last moment of the lease is still the lease");
}

#[test]
fn the_clock_cannot_be_used_to_stretch_what_was_given() {
    let mut guard = held();
    let permit = allowed(&mut guard, Op::Act, NOW + 1);
    let late = NOW + TTL + 5;
    assert_eq!(denied(guard.decide(&minimal(Op::Act), &facts(), late)), Reason::LeaseExpired);
    // An earlier time, to find a lease that is still alive, or to make a permit younger, is told apart from the lease.
    assert_eq!(denied(guard.decide(&minimal(Op::Act), &facts(), NOW + 2)), Reason::ClockWentBack);
    assert_eq!(denied_of(guard.execute(permit, &facts(), NOW + 3)), Reason::ClockWentBack);
    assert_eq!(guard.holder(NOW + 2), None);
}

#[test]
fn what_can_not_be_taken_back_is_asked_again_every_time() {
    let mut guard = held_long();
    let mut at = NOW + 1;
    let mut last = 0;
    for round in 0..5 {
        assert_eq!(denied(guard.decide(&sends(), &facts(), at)), Reason::ApprovalNeeded, "{round}");
        let ask = guard.pending(at).expect("a question is open").id;
        assert!(ask > last, "{round}: every question has a number of its own");
        last = ask;
        guard.approve(ask, Channel::Screen, at + 1).expect("the person says yes");
        let permit = allowed_sends(&mut guard, at + 2);
        guard.execute(permit, &facts(), at + 3).expect("done, once");
        assert_eq!(guard.approve(ask, Channel::Screen, at + 4), Err(Reason::NoAsk), "{round}: a yes is not kept");
        at += 10;
    }
}

/// The permit of `sends`, which the guard allows once the person has said yes.
fn allowed_sends(guard: &mut Guard, at: Millis) -> Permit {
    match guard.decide(&sends(), &facts(), at) {
        Verdict::Allow(permit) => permit,
        other => panic!("sends was expected to be allowed, and this is {other:?}"),
    }
}

#[test]
fn the_number_of_an_old_question_does_not_answer_a_new_one() {
    let (mut guard, first) = asked(&sends(), NOW + 1);
    guard.dismiss(first.id, NOW + 2);
    let typing = doing(Op::Act, json!({ "kind": "type", "text": "hello\n" }));
    assert_eq!(denied(guard.decide(&typing, &facts(), NOW + 3)), Reason::ApprovalNeeded);
    let second = guard.pending(NOW + 3).expect("a new question is open");
    assert_ne!(second.id, first.id);
    assert_eq!(guard.approve(first.id, Channel::Screen, NOW + 4), Err(Reason::NoAsk));
    guard.approve(second.id, Channel::Screen, NOW + 5).expect("the number of the new question answers it");
}

#[test]
fn a_yes_that_comes_after_something_changed_is_too_late() {
    for event in EVERY_EVENT {
        let (mut guard, first) = asked(&sends(), NOW + 1);
        guard.event(event, NOW + 2);
        assert_eq!(guard.approve(first.id, Channel::Screen, NOW + 3), Err(Reason::NoAsk), "{event:?}");
    }
}

fn staged(stage: &str) -> (Guard, Option<Permit>) {
    match stage {
        "just given" => (held_long(), None),
        "paused by the agent" => {
            let mut guard = held_long();
            allowed(&mut guard, Op::Pause, NOW + 1);
            (guard, None)
        }
        "held still by the person" => {
            let mut guard = held_long();
            guard.event(HostEvent::Manual, NOW + 1);
            (guard, None)
        }
        "asked" => (asked(&sends(), NOW + 1).0, None),
        "answered yes" => (approved(&sends(), NOW + 1).0, None),
        "allowed and waiting" => {
            let mut guard = held_long();
            let permit = allowed(&mut guard, Op::Act, NOW + 1);
            (guard, Some(permit))
        }
        other => panic!("there is no stage {other}"),
    }
}

#[test]
fn escape_twice_takes_the_lease_back_at_every_stage() {
    let stages =
        ["just given", "paused by the agent", "held still by the person", "asked", "answered yes", "allowed and waiting"];
    for stage in stages {
        let (mut guard, permit) = staged(stage);
        let first = NOW + 100;
        guard.event(HostEvent::Escape, first);
        guard.event(HostEvent::Escape, first + DOUBLE_ESCAPE_MS);
        let after = first + DOUBLE_ESCAPE_MS + 1;
        assert_eq!(guard.holder(after), None, "{stage}");
        assert_eq!(guard.pending(after), None, "{stage}: no question stays open");
        for op in [Op::Act, Op::Replay, Op::Pause, Op::Stop, Op::Resume] {
            let verdict = guard.decide(&minimal(op), &facts(), after);
            assert_eq!(denied(verdict), Reason::LeaseRevoked, "{stage} {}", op.word());
        }
        if let Some(permit) = permit {
            assert_eq!(denied_of(guard.execute(permit, &facts(), after)), Reason::LeaseRevoked, "{stage}: a permit");
        }
        // What was said yes to goes with the lease: the next lease is asked about the same thing anew.
        guard.give(Grant { lease: "lease-2".into(), ..grant() }, after + 1).expect("a new yes gives a new lease");
        let again = with(sends(), "lease", json!("lease-2"));
        assert_eq!(denied(guard.decide(&again, &facts(), after + 2)), Reason::ApprovalNeeded, "{stage}");
    }
}

#[test]
fn a_lease_that_was_taken_back_is_not_given_again() {
    let mut guard = held_long();
    guard.event(HostEvent::Escape, NOW + 1);
    guard.event(HostEvent::Escape, NOW + 2);
    assert_eq!(guard.give(grant(), NOW + 3), Err(Reason::LeaseRetired));
    assert_eq!(guard.give(Grant { thread: OTHER.into(), ..grant() }, NOW + 4), Err(Reason::LeaseRetired));
}

#[test]
fn escape_pressed_twice_with_something_between_is_not_twice() {
    let mut guard = held_long();
    guard.event(HostEvent::Escape, NOW + 1);
    guard.event(HostEvent::Escape, NOW + 1 + DOUBLE_ESCAPE_MS + 1);
    assert!(guard.holder(NOW + 2_000).is_some(), "two that are far apart only hold the lease still");
}

#[test]
fn a_grant_that_is_replayed_long_after_is_stopped_by_its_age_when_the_old_words_are_forgotten() {
    let mut guard = Guard::new();
    let mut at = NOW;
    for n in 0..MOST_RETIRED + 10 {
        let word = format!("lease-{n}");
        guard.give(Grant { lease: word.clone(), ..grant() }, at).expect("a new word is given");
        let stop = with(minimal(Op::Stop), "lease", json!(word));
        assert!(guard.decide(&stop, &facts(), at + 1).is_allowed());
        at += 10;
    }
    // The memory of old words is bounded, and the first is gone from it. The age of the yes does not need memory.
    let first = Grant { lease: "lease-0".into(), clicked_at: NOW, ..grant() };
    assert_eq!(guard.grant(first, at), Err(Reason::GrantStale));
    let last = format!("lease-{}", MOST_RETIRED + 9);
    assert_eq!(guard.give(Grant { lease: last, ..grant() }, at), Err(Reason::LeaseRetired));
}

#[test]
fn two_agents_that_ask_for_the_window_at_once_leave_one_lease_and_the_other_none() {
    let mut guard = Guard::new();
    guard.give(grant(), NOW).expect("the first yes is taken");
    let rival = Grant { lease: "lease-2".into(), thread: OTHER.into(), ..grant() };
    assert_eq!(guard.give(rival, NOW), Err(Reason::LeaseBusy));
    let theirs = facts_of(OTHER);
    let request = json!({
        "v": 1, "op": "act", "thread": OTHER, "lease": "lease-2", "window": WINDOW, "generation": GENERATION,
        "frame": FRAME, "selector": "ref-3", "action": "press"
    });
    let asked_for = guard.decide(&request, &theirs, NOW + 1);
    assert_eq!(denied(asked_for), Reason::NoLease, "it is not told who holds the window");
    let word = with(request, "lease", json!(LEASE));
    let with_the_word = guard.decide(&word, &theirs, NOW + 2);
    assert_eq!(denied(with_the_word), Reason::NoLease, "and the word of the other lease is no use");
    assert!(guard.decide(&minimal(Op::Act), &facts(), NOW + 3).is_allowed(), "the lease that was given is still good");
}

#[test]
fn a_click_retires_queued_keys_and_questions_but_allows_the_next_step() {
    let mut guard = held();
    let click = allowed(&mut guard, Op::Act, NOW);
    let typing = doing(Op::Act, keys(&["a"]));
    let Verdict::Allow(queued) = guard.decide(&typing, &facts(), NOW) else { panic!() };
    assert_eq!(denied(guard.decide(&sends(), &facts(), NOW)), Reason::ApprovalNeeded);
    let ask = guard.pending(NOW).unwrap();
    let step = guard.execute(click, &facts(), NOW).unwrap();
    guard.delivered(step);
    assert_eq!(guard.approve(ask.id, Channel::Screen, NOW), Err(Reason::NoAsk));
    assert_eq!(denied_of(guard.execute(queued, &facts(), NOW)), Reason::Flushed);
    let Verdict::Allow(next) = guard.decide(&typing, &facts(), NOW) else { panic!() };
    let step = guard.execute(next, &facts(), NOW).unwrap();
    guard.delivered(step);
}

#[test]
fn returning_to_the_same_window_does_not_restore_queued_clicks() {
    for changed in [
        host_with(|window| window.foreground = false),
        host_with(|window| window.frame = "resized".into()),
        found(Target { reachable: false, ..Target::plain() }),
    ] {
        let mut guard = held();
        let click = allowed(&mut guard, Op::Act, NOW);
        let keys = allowed(&mut guard, Op::Act, NOW);
        assert!(guard.execute(keys, &changed, NOW).is_err());
        assert_eq!(denied_of(guard.execute(click, &facts(), NOW)), Reason::Flushed);
        let fresh = allowed(&mut guard, Op::Act, NOW);
        assert!(guard.execute(fresh, &facts(), NOW).is_ok());
    }
}
