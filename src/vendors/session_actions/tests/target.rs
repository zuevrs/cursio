//! Who a view is about, and that a view is made again at dispatch from what is in hand and never kept.

use super::*;

#[test]
fn a_generation_differs_by_restart_and_by_session_and_is_the_same_for_the_same() {
    let first = Target::generation_of(1, Some("s1"));
    assert_eq!(first, Target::generation_of(1, Some("s1")));
    assert_ne!(first, Target::generation_of(2, Some("s1")));
    assert_ne!(first, Target::generation_of(1, Some("s2")));
    // The restarts are in the high half and the session's name in the low half.
    assert_eq!(first >> 32, 1);
    assert_eq!(Target::generation_of(0, None), Target::generation_of(0, Some("")));
}

#[test]
fn two_targets_are_the_same_only_where_all_six_things_are() {
    let a = here("claude", "s1");
    assert_eq!(a, a.clone());
    let others = [
        Target { host: "other-computer".into(), ..a.clone() },
        Target { project: "/work/other".into(), ..a.clone() },
        Target { agent: "codex".into(), ..a.clone() },
        Target { account: "work".into(), ..a.clone() },
        Target { session: Some("s2".into()), ..a.clone() },
        Target { generation: Target::generation_of(2, Some("s1")), ..a.clone() },
    ];
    for other in &others {
        assert_ne!(other, &a);
    }
    // A target that was begun again after a restart of the same agent in the same session is another target.
    assert_ne!(others[5], a);
}

#[test]
fn a_view_names_the_target_it_was_made_for_and_the_run_it_was_made_from() {
    let a = here("claude", "s1");
    let view = SessionActions::of(a.clone(), &claude_said(), &Live::idle());
    assert_eq!(view.target, a);
    assert_eq!(view.said, claude_said());
}

#[test]
fn a_view_made_again_at_dispatch_reads_the_state_of_the_thread_afresh() {
    let a = here("claude", "s1");
    let said = claude_said();
    let before = SessionActions::of(a.clone(), &said, &Live::idle());
    assert!(before.text.is_confirmed());
    // The line went down between the look and the send: the answer at dispatch says so, and the one that was made before is not asked again.
    let later = SessionActions::of(a.clone(), &said, &Live { line: false, ..Live::idle() });
    assert_eq!(later.text.blocked_by(), Some(Block::Line));
    assert_eq!(later.way(Want::Send), Way::Refused(Block::Line));
    assert_eq!(before.way(Want::Send), Way::NewTurn, "a view is a value: it is not changed by what is made after it");
}

#[test]
fn a_permission_that_was_revoked_while_a_view_was_in_hand_is_gone_from_the_view_made_at_dispatch() {
    let a = here("claude", "s1");
    let asked = Live { working: true, pending: Pending::Permission(Offers::UNSAID), ..Live::idle() };
    let with_ask = SessionActions::of(a.clone(), &claude_said(), &asked);
    assert!(with_ask.allow_once.is_confirmed());
    let revoked = SessionActions::of(a, &claude_said(), &Live { working: true, ..Live::idle() });
    assert_eq!(revoked.allow_once.blocked_by(), Some(Block::NoPermissionAsked));
}
