//! The Thread and the lease: who may work, for how long, and that there is one lease at a time.

use super::rig::*;
use super::*;
use serde_json::json;

/// A request of an operation from the other Thread, and the host that it came through.
fn as_other(op: Op) -> (Value, Facts) {
    (with(minimal(op), "thread", json!(OTHER)), facts_of(OTHER))
}

fn another(word: &str) -> Grant {
    Grant { lease: word.into(), ..grant() }
}

#[test]
fn the_lease_of_a_thread_lets_it_act_and_replay() {
    for op in [Op::Act, Op::Replay] {
        let verdict = held().decide(&minimal(op), &facts(), NOW + 1);
        assert!(verdict.is_allowed(), "{}", op.word());
    }
}

#[test]
fn a_thread_that_holds_nothing_is_told_there_is_no_lease_whoever_holds_one() {
    for op in [Op::Act, Op::Replay, Op::Stop, Op::Pause, Op::Resume] {
        let mut guard = held();
        let (request, host) = as_other(op);
        // With the word of the lease of the other Thread, and with a word of its own making: the same answer, so that
        // there is nothing to learn from it.
        for word in [LEASE, "lease-2"] {
            let request = with(request.clone(), "lease", json!(word));
            assert_eq!(denied(guard.decide(&request, &host, NOW + 1)), Reason::NoLease, "{} {word}", op.word());
        }
        assert!(guard.holder(NOW + 1).is_some(), "the lease of the first Thread is where it was");
    }
}

#[test]
fn a_word_that_is_not_the_lease_does_not_open_it() {
    let near = ["lease-2", "Lease-1", "LEASE-1", "lease-", "lease-11", "ease-1", "lease-1-", "l", "lease_1"];
    for op in [Op::Act, Op::Replay, Op::Stop, Op::Pause, Op::Resume] {
        for word in near {
            let mut guard = held();
            let request = with(minimal(op), "lease", json!(word));
            let reason = denied(guard.decide(&request, &facts(), NOW + 1));
            assert_eq!(reason, Reason::LeaseMismatch, "{} {word}", op.word());
            assert!(guard.holder(NOW + 1).is_some(), "a wrong word does not end the lease");
        }
    }
}

#[test]
fn a_word_that_is_not_an_id_is_refused_for_its_form() {
    let long = "x".repeat(MOST_ID_BYTES + 1);
    let odd = [
        json!(""),
        json!(" lease-1"),
        json!("lease-1 "),
        json!("lease\u{0}1"),
        json!("lease-1\n"),
        json!("l\u{e9}ase-1"),
        json!("lease-1\u{200b}"),
        json!(long),
        json!(1),
        json!(null),
        json!(["lease-1"]),
        json!({ "id": "lease-1" }),
    ];
    for word in odd {
        let request = with(minimal(Op::Act), "lease", word.clone());
        let reason = denied(held().decide(&request, &facts(), NOW + 1));
        assert_eq!(reason, Reason::Bad(Field::Lease), "{word}");
    }
}

#[test]
fn a_lease_lasts_up_to_its_time_and_not_a_moment_longer() {
    let end = NOW + TTL;
    let mut guard = held();
    assert!(guard.decide(&minimal(Op::Act), &facts(), end - 1).is_allowed());
    let holder = Holder { thread: THREAD.into(), window: WINDOW.into(), expires_at: end, paused: None };
    assert_eq!(guard.holder(end - 1), Some(holder));
    assert_eq!(guard.holder(end), None, "at its end it is over, before anyone asks");
    for op in [Op::Act, Op::Replay, Op::Stop, Op::Pause, Op::Resume] {
        let mut guard = held();
        assert_eq!(denied(guard.decide(&minimal(op), &facts(), end)), Reason::LeaseExpired, "{}", op.word());
    }
}

#[test]
fn a_lease_that_is_over_stays_over() {
    let end = NOW + TTL;
    let mut guard = held();
    assert_eq!(denied(guard.decide(&minimal(Op::Act), &facts(), end)), Reason::LeaseExpired);
    for later in [end + 1, end + 1_000_000, Millis::MAX] {
        assert_eq!(denied(guard.decide(&minimal(Op::Act), &facts(), later)), Reason::LeaseExpired);
        assert_eq!(denied(guard.decide(&minimal(Op::Stop), &facts(), later)), Reason::LeaseExpired);
    }
    // Its own Thread is told how it ended. Another word, and another Thread, are told that there is none.
    let made_up = with(minimal(Op::Act), "lease", json!("lease-2"));
    assert_eq!(denied(guard.decide(&made_up, &facts(), Millis::MAX)), Reason::NoLease);
    let (request, host) = as_other(Op::Act);
    assert_eq!(denied(guard.decide(&request, &host, Millis::MAX)), Reason::NoLease);
}

#[test]
fn no_lease_lasts_longer_than_the_most_that_a_person_can_give() {
    let mut guard = Guard::new();
    guard.give(Grant { ttl: Millis::MAX, ..grant() }, NOW).expect("the lease is given");
    let end = NOW + MOST_LEASE_MS;
    assert!(guard.decide(&minimal(Op::Act), &facts(), end - 1).is_allowed());
    assert_eq!(denied(guard.decide(&minimal(Op::Act), &facts(), end)), Reason::LeaseExpired);
}

#[test]
fn a_time_at_the_end_of_the_clock_does_not_wrap() {
    let late = Millis::MAX - 5;
    let mut guard = Guard::new();
    guard.give(Grant { ttl: 100, ..grant() }, late).expect("the lease is given");
    assert!(guard.decide(&minimal(Op::Act), &facts(), Millis::MAX - 1).is_allowed());
    assert_eq!(denied(guard.decide(&minimal(Op::Act), &facts(), Millis::MAX)), Reason::LeaseExpired);
    // A lease that begins at the very end has no time at all.
    let mut guard = Guard::new();
    guard.give(grant(), Millis::MAX).expect("the lease is given");
    assert_eq!(denied(guard.decide(&minimal(Op::Act), &facts(), Millis::MAX)), Reason::LeaseExpired);
}

#[test]
fn a_lease_for_no_time_is_not_given() {
    let mut guard = Guard::new();
    assert_eq!(guard.give(Grant { ttl: 0, ..grant() }, NOW), Err(Reason::BadGrant));
    assert_eq!(guard.holder(NOW), None);
}

#[test]
fn there_is_one_lease_at_a_time_whoever_asks() {
    let others = [
        grant(),
        another("lease-2"),
        Grant { thread: OTHER.into(), ..another("lease-2") },
        Grant { window: "window-2".into(), ..another("lease-2") },
        Grant { thread: OTHER.into(), window: "window-2".into(), identity: "run-2".into(), ..another("lease-2") },
    ];
    for other in others {
        let mut guard = held();
        assert_eq!(guard.give(other, NOW + 1), Err(Reason::LeaseBusy));
        let holder = guard.holder(NOW + 1).expect("the lease that is held is not touched");
        assert_eq!((holder.thread.as_str(), holder.window.as_str()), (THREAD, WINDOW));
        assert!(guard.decide(&minimal(Op::Act), &facts(), NOW + 2).is_allowed());
    }
}

#[test]
fn a_lease_word_is_never_given_twice() {
    let mut given_up = held();
    assert!(given_up.decide(&minimal(Op::Stop), &facts(), NOW + 1).is_allowed());
    let mut run_out = held();
    for (guard, at) in [(&mut given_up, NOW + 2), (&mut run_out, NOW + TTL)] {
        assert_eq!(guard.give(grant(), at), Err(Reason::LeaseRetired));
        assert_eq!(guard.give(Grant { thread: OTHER.into(), ..grant() }, at), Err(Reason::LeaseRetired));
        assert_eq!(guard.holder(at), None);
        guard.give(another("lease-2"), at).expect("a new word is given");
    }
}

#[test]
fn a_grant_that_is_refused_does_not_use_up_its_word() {
    let mut guard = held();
    assert_eq!(guard.give(another("lease-2"), NOW + 1), Err(Reason::LeaseBusy));
    assert!(guard.decide(&minimal(Op::Stop), &facts(), NOW + 2).is_allowed());
    guard.give(another("lease-2"), NOW + 3).expect("the word was not used");
}

#[test]
fn a_thread_is_told_how_its_lease_ended_and_no_other_thread_is() {
    let mut given_up = held();
    assert!(given_up.decide(&minimal(Op::Stop), &facts(), NOW + 1).is_allowed());
    let mut run_out = held();
    let ended = [(&mut given_up, Reason::LeaseEnded, NOW + 2), (&mut run_out, Reason::LeaseExpired, NOW + TTL)];
    for (guard, reason, at) in ended {
        for op in [Op::Act, Op::Replay, Op::Stop, Op::Pause, Op::Resume] {
            assert_eq!(denied(guard.decide(&minimal(op), &facts(), at)), reason, "{}", op.word());
            let (request, host) = as_other(op);
            assert_eq!(denied(guard.decide(&request, &host, at)), Reason::NoLease, "{}", op.word());
        }
    }
}

#[test]
fn only_the_thread_that_holds_the_lease_can_give_it_up() {
    let mut guard = held();
    let (request, host) = as_other(Op::Stop);
    assert_eq!(denied(guard.decide(&request, &host, NOW + 1)), Reason::NoLease);
    let wrong = with(minimal(Op::Stop), "lease", json!("lease-2"));
    assert_eq!(denied(guard.decide(&wrong, &facts(), NOW + 1)), Reason::LeaseMismatch);
    assert!(guard.holder(NOW + 1).is_some(), "neither of them ended it");
    assert!(guard.decide(&minimal(Op::Stop), &facts(), NOW + 2).is_allowed());
    assert_eq!(guard.holder(NOW + 2), None);
    assert_eq!(denied(guard.decide(&minimal(Op::Stop), &facts(), NOW + 3)), Reason::LeaseEnded);
}

#[test]
fn work_is_for_the_thread_that_the_person_has_open() {
    let hosts = [Facts { selected: None, ..facts() }, Facts { selected: Some(OTHER.into()), ..facts() }];
    for host in hosts {
        for op in [Op::Act, Op::Replay] {
            let mut guard = held();
            assert_eq!(denied(guard.decide(&minimal(op), &host, NOW + 1)), Reason::ThreadNotSelected, "{}", op.word());
            assert!(guard.holder(NOW + 1).is_some(), "the lease is not given up by a refusal");
            assert!(guard.decide(&minimal(op), &facts(), NOW + 2).is_allowed(), "it works once the Thread is open");
        }
        // Giving the lease up is allowed from any Thread view: it can only make less happen.
        assert!(held().decide(&minimal(Op::Stop), &host, NOW + 1).is_allowed());
    }
}

#[test]
fn a_request_cannot_claim_a_thread_that_it_did_not_come_from() {
    let mut guard = held();
    for op in Op::ALL {
        let denial = denied(guard.decide(&minimal(op), &facts_of(OTHER), NOW + 1));
        assert_eq!(denial, Reason::ThreadMismatch, "{}", op.word());
    }
    assert!(guard.decide(&minimal(Op::Act), &facts(), NOW + 2).is_allowed(), "the lease is where it was");
}

#[test]
fn a_look_needs_no_lease_and_does_not_touch_the_one_that_is_held() {
    let mut guard = held();
    for op in [Op::Preview, Op::Show] {
        let (request, host) = as_other(op);
        assert!(guard.decide(&request, &host, NOW + 1).is_allowed(), "{}", op.word());
    }
    assert_eq!(guard.holder(NOW + 1).map(|holder| holder.thread), Some(THREAD.to_string()));
}

#[test]
fn a_clock_that_goes_back_cannot_lengthen_a_lease() {
    let mut guard = held();
    assert!(guard.decide(&minimal(Op::Act), &facts(), NOW + 30_000).is_allowed());
    for op in Op::ALL {
        let denial = denied(guard.decide(&minimal(op), &facts(), NOW + 29_999));
        assert_eq!(denial, Reason::ClockWentBack, "{}", op.word());
    }
    assert_eq!(guard.give(another("lease-2"), NOW), Err(Reason::ClockWentBack));
    assert_eq!(denied(guard.decide(&minimal(Op::Act), &facts(), NOW + TTL)), Reason::LeaseExpired);
}

#[test]
fn a_grant_that_is_not_whole_is_refused_and_gives_nothing() {
    let long = "x".repeat(MOST_ID_BYTES + 1);
    for word in ["", " ", "a b", "tab\t", "n\u{e9}", "line\n", "\u{200b}", long.as_str()] {
        let cases = [
            Grant { lease: word.into(), ..grant() },
            Grant { thread: word.into(), ..grant() },
            Grant { window: word.into(), ..grant() },
            Grant { identity: word.into(), ..grant() },
        ];
        for case in cases {
            let mut guard = Guard::new();
            assert_eq!(guard.give(case, NOW), Err(Reason::BadGrant), "{word:?}");
            assert_eq!(guard.holder(NOW), None);
        }
    }
    let longest = "x".repeat(MOST_ID_BYTES);
    Guard::new().give(Grant { lease: longest, ..grant() }, NOW).expect("the longest id is whole");
}

#[test]
fn only_a_click_on_the_screen_gives_a_lease_and_only_to_an_agent() {
    for channel in [Channel::Voice, Channel::Remote] {
        let mut guard = Guard::new();
        assert_eq!(guard.give(Grant { channel, ..grant() }, NOW), Err(Reason::NotOnScreen));
        assert_eq!(guard.holder(NOW), None);
    }
    let mut guard = Guard::new();
    assert_eq!(guard.give(Grant { caller: Caller::Bot, ..grant() }, NOW), Err(Reason::BotPreparesOnly));
    assert_eq!(guard.holder(NOW), None);
    guard.give(grant(), NOW).expect("the same word is given when it is asked for properly");
}

#[test]
fn what_was_allowed_before_is_flushed_when_a_lease_is_given_or_ends() {
    let mut guard = Guard::new();
    let before = guard.epoch;
    guard.give(grant(), NOW).expect("the lease is given");
    let given = guard.epoch;
    assert!(given > before);
    let Verdict::Allow(permit) = guard.decide(&minimal(Op::Act), &facts(), NOW + 1) else { panic!("allowed") };
    assert_eq!((permit.epoch, guard.epoch), (given, given), "work does not change what holds");
    assert!(guard.decide(&minimal(Op::Stop), &facts(), NOW + 2).is_allowed());
    assert!(guard.epoch > given, "a lease that is given up flushes");
    let mut run_out = held();
    let held_at = run_out.epoch;
    assert_eq!(denied(run_out.decide(&minimal(Op::Act), &facts(), NOW + TTL)), Reason::LeaseExpired);
    assert!(run_out.epoch > held_at, "a lease that runs out flushes");
}

#[test]
fn what_is_printed_of_a_grant_a_guard_or_a_request_does_not_carry_the_lease() {
    let request = Request::parse(&minimal(Op::Act)).expect("the request is read");
    for text in [format!("{:?}", grant()), format!("{:?}", held()), format!("{request:?}")] {
        assert!(!text.contains(LEASE), "{text}");
    }
}

#[test]
fn words_are_compared_whole() {
    assert!(same("", ""));
    assert!(same("lease-1", "lease-1"));
    for other in ["", "lease", "lease-1x", "lease-2", "Lease-1", "lease-1\0"] {
        assert!(!same("lease-1", other), "{other:?}");
        assert!(!same(other, "lease-1"), "{other:?}");
    }
}
