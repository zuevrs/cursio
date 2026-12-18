//! A lease is not kept across a restart: nothing that a person said yes to is written down, a yes that was kept is too
//! old to be given again, and a guard that is made new has never heard of what an earlier one allowed.

use super::rig::*;
use super::*;
use std::marker::PhantomData;

/// What a type has or lacks, found out from the type alone: for each trait, an inherent constant that only a type with
/// the trait has is taken before the constant that every type has.
macro_rules! probe {
    ($probe:ident, $lacks:ident: $($bound:tt)+) => {
        struct $probe<T>(PhantomData<T>);
        trait $lacks {
            const HAS: bool = false;
        }
        impl<T> $lacks for $probe<T> {}
        impl<T: $($bound)+> $probe<T> {
            const HAS: bool = true;
        }
    };
}

probe!(CloneProbe, NotClone: Clone);
probe!(CopyProbe, NotCopy: Copy);
probe!(DefaultProbe, NotDefault: Default);
probe!(WriteProbe, NotWrite: serde::Serialize);
probe!(ReadProbe, NotRead: serde::de::DeserializeOwned);

/// Whether the type has the trait: `has!(clone Guard)`.
macro_rules! has {
    (clone $type:ty) => {
        <CloneProbe<$type>>::HAS
    };
    (copy $type:ty) => {
        <CopyProbe<$type>>::HAS
    };
    (default $type:ty) => {
        <DefaultProbe<$type>>::HAS
    };
    (write $type:ty) => {
        <WriteProbe<$type>>::HAS
    };
    (read $type:ty) => {
        <ReadProbe<$type>>::HAS
    };
}

#[test]
fn the_probe_finds_a_trait_that_a_type_has_and_one_that_it_lacks() {
    const { assert!(has!(clone String) && has!(copy u8) && has!(default String)) };
    const { assert!(has!(write String) && has!(read String)) };
    const { assert!(!has!(clone Guard) && !has!(copy Guard) && !has!(write Guard) && !has!(read Guard)) };
    const { assert!(!has!(default Permit)) };
}

#[test]
fn nothing_that_gives_the_right_to_work_is_copied_or_made_up() {
    const { assert!(!has!(clone Guard) && !has!(copy Guard)) };
    const { assert!(!has!(clone Permit) && !has!(copy Permit) && !has!(default Permit)) };
    const { assert!(!has!(clone Cleared) && !has!(copy Cleared) && !has!(default Cleared)) };
    const { assert!(!has!(clone Verdict) && !has!(copy Verdict) && !has!(default Verdict)) };
}

#[test]
fn nothing_that_gives_the_right_to_work_is_written_out_or_read_back() {
    const { assert!(!has!(write Guard) && !has!(read Guard)) };
    const { assert!(!has!(write Permit) && !has!(read Permit)) };
    const { assert!(!has!(write Cleared) && !has!(read Cleared)) };
    const { assert!(!has!(write Verdict) && !has!(read Verdict)) };
    const { assert!(!has!(write Grant) && !has!(read Grant)) };
    const { assert!(!has!(write Request) && !has!(read Request)) };
}

#[test]
fn a_new_guard_holds_nothing_whatever_the_old_one_held() {
    let mut old = held_long();
    let _permit = allowed(&mut old, Op::Act, NOW + 1);
    let mut new = Guard::new();
    assert_eq!(new.holder(NOW + 2), None);
    assert_eq!(new.pending(NOW + 2), None);
    for op in [Op::Act, Op::Replay, Op::Resume, Op::Pause, Op::Stop] {
        assert_eq!(denied(new.decide(&minimal(op), &facts(), NOW + 2)), Reason::NoLease, "{}", op.word());
    }
}

#[test]
fn a_permit_of_a_lost_guard_is_void_in_a_new_one_even_with_the_same_lease_and_count() {
    let mut old = held();
    let permit = allowed(&mut old, Op::Act, NOW + 1);
    // The same yes, at the same time: what counts the flushes is at the same number as it was.
    let mut new = held();
    assert_eq!(denied_of(new.execute(permit, &facts(), NOW + 2)), Reason::Flushed);
    let own = allowed(&mut new, Op::Act, NOW + 3);
    new.execute(own, &facts(), NOW + 4).expect("what the new guard allowed is done");
}

#[test]
fn what_was_asked_and_answered_before_is_not_in_a_new_guard() {
    let mut old = held_long();
    assert_eq!(denied(old.decide(&doing(Op::Act, keys(&["cmd-return"])), &facts(), NOW + 1)), Reason::ApprovalNeeded);
    let ask = old.pending(NOW + 1).expect("a question is open").id;
    let mut new = held_long();
    assert_eq!(new.approve(ask, Channel::Screen, NOW + 2), Err(Reason::NoAsk));
    assert_eq!(new.pending(NOW + 2), None);
}

#[test]
fn a_yes_that_was_kept_is_not_given_again_when_the_app_starts_again() {
    for later in [GRANT_FRESH_MS + 1, 60_000, 3_600_000, Millis::MAX - NOW] {
        let mut guard = Guard::new();
        assert_eq!(guard.grant(grant(), NOW + later), Err(Reason::GrantStale), "{later}");
        assert_eq!(guard.holder(NOW + later), None);
    }
}

#[test]
fn a_yes_that_is_given_as_it_is_said_is_taken_and_so_is_one_a_moment_old() {
    for age in [0, 1, GRANT_FRESH_MS - 1, GRANT_FRESH_MS] {
        assert_eq!(Guard::new().grant(grant(), NOW + age), Ok(()), "a yes of {age} ms ago is taken");
    }
    assert_eq!(Guard::new().grant(grant(), NOW + GRANT_FRESH_MS + 1), Err(Reason::GrantStale));
}

#[test]
fn a_yes_that_is_yet_to_come_is_no_yes_either() {
    // After the computer starts again the steady clock begins again, and a time written down can be ahead of it.
    for ahead in [1, 1_000, GRANT_FRESH_MS, Millis::MAX - NOW] {
        let kept = Grant { clicked_at: NOW + ahead, ..grant() };
        assert_eq!(Guard::new().grant(kept, NOW), Err(Reason::GrantStale), "{ahead}");
    }
}

#[test]
fn a_stale_yes_changes_nothing_and_the_next_yes_is_taken() {
    let mut guard = Guard::new();
    assert_eq!(guard.grant(grant(), NOW + GRANT_FRESH_MS + 1), Err(Reason::GrantStale));
    assert_eq!(guard.holder(NOW + GRANT_FRESH_MS + 1), None);
    guard.give(grant(), NOW + GRANT_FRESH_MS + 2).expect("a yes that is said now is taken");
}

#[test]
fn a_stale_yes_does_not_end_a_lease_that_is_held() {
    let mut guard = held();
    assert_eq!(guard.grant(Grant { lease: "lease-2".into(), ..grant() }, NOW + 60_000 - 1), Err(Reason::GrantStale));
    assert!(guard.holder(NOW + 1).is_some(), "the lease that is held is still held");
}

#[test]
fn a_lease_counts_from_the_yes_and_not_from_the_moment_that_it_is_given() {
    let mut guard = Guard::new();
    guard.grant(Grant { ttl: 10_000, ..grant() }, NOW + 4_000).expect("a yes of 4 seconds ago is taken");
    assert_eq!(guard.holder(NOW + 4_000).expect("held").expires_at, NOW + 10_000);
    assert!(guard.holder(NOW + 9_999).is_some());
    assert!(guard.holder(NOW + 10_000).is_none());
}

#[test]
fn a_yes_that_is_older_than_its_lease_gives_a_lease_that_is_over_at_once() {
    let mut guard = Guard::new();
    guard.grant(Grant { ttl: 100, ..grant() }, NOW + 4_000).expect("the yes is a recent one");
    assert_eq!(guard.holder(NOW + 4_000), None);
    assert_eq!(denied(guard.decide(&minimal(Op::Act), &facts(), NOW + 4_001)), Reason::LeaseExpired);
}
