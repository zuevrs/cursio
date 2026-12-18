//! Everything selected and then deleted: a select-all followed by a key that deletes or cuts asks the person as a delete does, in the keys of one action and in two
//! requests, and so does writing over it (a key that types, a paste, text typed); a secret field refuses every form of it, with a yes or without.

use super::rig::*;
use super::*;
use serde_json::json;

/// What the keys of one action can not take back, by themselves.
fn risk_of_keys(list: &[&str]) -> Option<Risk> {
    let request = Request::parse(&doing(Op::Act, keys(list))).expect("the request is read");
    request.action().and_then(Action::risk)
}

/// Keys that empty a field: a select-all, and then a key that deletes or cuts. A select-all that is not a plain one is read as one, so that a question that was
/// not needed costs a press.
const EMPTIES: &[&[&str]] = &[
    &["cmd-a", "backspace"],
    &["ctrl-a", "backspace"],
    &["CMD-A", "BS"],
    &["command-a", "delete"],
    &["super-a", "del"],
    &["meta-a", "forwarddelete"],
    &["control+a", "backspace"],
    &["cmd-a", "cmd-x"],
    &["ctrl-a", "ctrl-x"],
    &["cmd-a", "tab", "backspace"],
    &["cmd-shift-a", "backspace"],
    &["a", "cmd-a", "backspace"],
    &["cmd-a", "cmd-a", "backspace"],
    &["cmd-a", "left", "backspace"],
];

/// Keys that empty nothing: each half of the chain by itself, the other way round, and a key that only looks like one.
const LEAVES: &[&[&str]] = &[
    &["cmd-a"],
    &["ctrl-a"],
    &["backspace"],
    &["bs"],
    &["cmd-x"],
    &["cmd-a", "cmd-c"],
    &["cmd-a", "left"],
    &["backspace", "cmd-a"],
    &["a", "backspace"],
    &["shift-a", "backspace"],
    &["alt-a", "backspace"],
    &["x", "backspace"],
    &["cmd-c", "cmd-v", "backspace"],
    &["cmd-s", "tab", "backspace"],
];

/// Lets `request` through and does it, as a host that cleared it does.
fn done(guard: &mut Guard, request: &Value, at: Millis) {
    let Verdict::Allow(permit) = guard.decide(request, &facts(), at) else { panic!("{request} was expected to be let through") };
    guard.execute(permit, &facts(), at).unwrap_or_else(|reason| panic!("{request} was not done: {}", reason.code()));
}

/// Does `request`, and asks the person first if the guard wants to, who says yes: a doing that the person has agreed to.
fn done_with_a_yes(guard: &mut Guard, request: &Value, at: Millis) {
    if matches!(guard.decide(request, &facts(), at), Verdict::Deny(Reason::ApprovalNeeded)) {
        let ask = guard.pending(at).expect("the person is asked");
        guard.approve(ask.id, Channel::Screen, at + 1).expect("the person says yes");
        done(guard, request, at + 2);
    } else {
        done(guard, request, at);
    }
}

fn asks(guard: &mut Guard, request: &Value, host: &Facts, at: Millis) -> bool {
    matches!(guard.decide(request, host, at), Verdict::Deny(Reason::ApprovalNeeded))
}

#[test]
fn keys_that_select_everything_and_then_delete_are_a_delete_and_each_half_alone_is_not() {
    for chain in EMPTIES {
        assert_eq!(risk_of_keys(chain), Some(Risk::Delete), "{chain:?}");
    }
    for chain in LEAVES {
        assert_eq!(risk_of_keys(chain), None, "{chain:?}");
    }
}

#[test]
fn everything_selected_and_deleted_in_one_action_asks_and_is_done_once_for_each_yes() {
    for chain in EMPTIES {
        let mut guard = held_long();
        let request = doing(Op::Act, keys(chain));
        assert_eq!(denied(guard.decide(&request, &facts(), NOW + 1)), Reason::ApprovalNeeded, "{chain:?}");
        assert_eq!(guard.pending(NOW + 1).map(|ask| ask.risk), Some(Risk::Delete), "{chain:?}");
    }
    let request = doing(Op::Act, keys(&["ctrl-a", "backspace"]));
    let (mut guard, after) = approved(&request, NOW + 1);
    done(&mut guard, &request, after);
    assert_eq!(denied(guard.decide(&request, &facts(), after + 1)), Reason::ApprovalNeeded, "the yes is used up by the doing");
}

#[test]
fn a_replay_of_the_chain_asks_as_well() {
    let mut guard = held_long();
    let request = doing(Op::Replay, keys(&["cmd-a", "backspace"]));
    assert_eq!(denied(guard.decide(&request, &facts(), NOW + 1)), Reason::ApprovalNeeded);
    assert_eq!(guard.pending(NOW + 1).map(|ask| ask.risk), Some(Risk::Delete));
}

#[test]
fn a_select_all_and_then_a_delete_in_a_request_of_its_own_asks_for_the_delete() {
    for select in ["cmd-a", "ctrl-a", "Command+A", "super-a"] {
        let mut guard = held_long();
        // The select-all alone only selects: it is let through.
        done(&mut guard, &doing(Op::Act, keys(&[select])), NOW + 1);
        // What follows is no longer text being written: it empties what was selected.
        for delete in ["backspace", "bs", "cmd-x", "ctrl-x"] {
            let request = doing(Op::Act, keys(&[delete]));
            assert_eq!(denied(guard.decide(&request, &facts(), NOW + 2)), Reason::ApprovalNeeded, "{select} and then {delete}");
            assert_eq!(guard.pending(NOW + 2).map(|ask| ask.risk), Some(Risk::Delete), "{select} and then {delete}");
        }
    }
}

#[test]
fn the_yes_to_the_delete_empties_the_field_once_and_the_next_delete_is_text_again() {
    let mut guard = held_long();
    done(&mut guard, &doing(Op::Act, keys(&["cmd-a"])), NOW + 1);
    let delete = doing(Op::Act, keys(&["backspace"]));
    assert_eq!(denied(guard.decide(&delete, &facts(), NOW + 2)), Reason::ApprovalNeeded);
    let ask = guard.pending(NOW + 2).expect("the person is asked");
    guard.approve(ask.id, Channel::Screen, NOW + 3).expect("the person says yes");
    done(&mut guard, &delete, NOW + 4);
    assert!(guard.decide(&delete, &facts(), NOW + 5).is_allowed(), "nothing is selected now: a bare delete is text again");
}

#[test]
fn nothing_that_is_done_between_takes_the_selection_away_but_the_keys_that_remove_it() {
    // The element that a request names is the agent's word, and keys go to whatever has the keyboard: a click or typed text aimed at the element of
    // the select-all, or at another one, is no proof that the selection is gone, and a delete that follows asks.
    let between = [
        ("a click", json!("click")),
        ("a press", json!("press")),
        ("text typed", json!({ "kind": "type", "text": "x" })),
        ("a scroll", json!({ "kind": "scroll", "lines": 3 })),
        ("a key that moves the cursor", keys(&["left"])),
        ("a key that shrinks the selection", keys(&["shift-left"])),
        ("a copy", keys(&["cmd-c"])),
        ("a second select-all", keys(&["cmd-a"])),
    ];
    // Text typed over the selection asks the person first (a delete, as the keys that write over it are); once they have said yes and it is done, the selection is still not taken to be gone.
    for (what, action) in between {
        for aimed_at in ["ref-3", "ref-9"] {
            let mut guard = held_long();
            done(&mut guard, &doing(Op::Act, keys(&["cmd-a"])), NOW + 1);
            done_with_a_yes(&mut guard, &with(doing(Op::Act, action.clone()), "selector", json!(aimed_at)), NOW + 2);
            let delete = doing(Op::Act, keys(&["backspace"]));
            assert!(asks(&mut guard, &delete, &facts(), NOW + 10), "after {what} aimed at {aimed_at}");
        }
    }
}

#[test]
fn a_selection_that_was_only_asked_for_and_not_done_holds_nothing_against_a_delete() {
    let mut guard = held_long();
    // Let through and not done, as when a host does not go on: nothing was selected.
    assert!(guard.decide(&doing(Op::Act, keys(&["cmd-a"])), &facts(), NOW + 1).is_allowed());
    assert!(guard.decide(&doing(Op::Act, keys(&["backspace"])), &facts(), NOW + 2).is_allowed());
}

#[test]
fn a_selection_stays_the_windows_after_the_lease_that_made_it_and_not_in_another_run_of_the_app() {
    let mut guard = held_long();
    done(&mut guard, &doing(Op::Act, keys(&["ctrl-a"])), NOW + 1);
    assert!(guard.decide(&minimal(Op::Stop), &facts(), NOW + 2).is_allowed());

    // The person says yes again, to the same window of the same run: what was selected is still selected.
    guard.give(Grant { lease: "lease-2".into(), ttl: MOST_LEASE_MS, ..grant() }, NOW + 3).expect("a new lease is given");
    let delete = with(doing(Op::Act, keys(&["backspace"])), "lease", json!("lease-2"));
    assert_eq!(denied(guard.decide(&delete, &facts(), NOW + 4)), Reason::ApprovalNeeded);

    // Another run of the app has nothing that this one selected.
    let mut guard = held_long();
    done(&mut guard, &doing(Op::Act, keys(&["ctrl-a"])), NOW + 1);
    assert!(guard.decide(&minimal(Op::Stop), &facts(), NOW + 2).is_allowed());
    guard.give(Grant { lease: "lease-3".into(), identity: "run-2".into(), ttl: MOST_LEASE_MS, ..grant() }, NOW + 3).expect("a new lease is given");
    let host = host_with(|window| window.identity = "run-2".into());
    let delete = with(doing(Op::Act, keys(&["backspace"])), "lease", json!("lease-3"));
    assert!(guard.decide(&delete, &host, NOW + 4).is_allowed());
}

#[test]
fn a_secret_field_refuses_every_form_of_it_with_a_yes_or_without() {
    let secret = found(Target { protected: true, ..Target::plain() });
    let chain = doing(Op::Act, keys(&["cmd-a", "backspace"]));

    let mut guard = held_long();
    assert_eq!(denied(guard.decide(&chain, &secret, NOW + 1)), Reason::ProtectedInput);
    assert!(guard.pending(NOW + 1).is_none(), "the person is not asked: it is theirs to type");
    for half in [&["cmd-a"][..], &["ctrl-a"], &["backspace"], &["cmd-x"]] {
        let request = doing(Op::Act, keys(half));
        assert_eq!(denied(guard.decide(&request, &secret, NOW + 2)), Reason::ProtectedInput, "{half:?}");
    }
    let typing_a_secret = Facts { protected_input: true, ..facts() };
    assert_eq!(denied(guard.decide(&chain, &typing_a_secret, NOW + 3)), Reason::ProtectedInput);

    // A yes to the same keys in an ordinary field is no yes to a secret one.
    let (mut guard, after) = approved(&chain, NOW + 1);
    assert_eq!(denied(guard.decide(&chain, &secret, after)), Reason::ProtectedInput);
    let granted = guard.decide(&chain, &facts(), after + 1);
    assert!(granted.is_allowed(), "the yes is still good for the field that was asked about");

    // What an earlier request selected in an ordinary field is not deleted in a secret one by a request of its own.
    let mut guard = held_long();
    done(&mut guard, &doing(Op::Act, keys(&["cmd-a"])), NOW + 1);
    let delete = doing(Op::Act, keys(&["backspace"]));
    assert_eq!(denied(guard.decide(&delete, &secret, NOW + 2)), Reason::ProtectedInput);
}

#[test]
fn stop_takes_the_question_and_the_yes_of_the_delete_back() {
    let chain = doing(Op::Act, keys(&["cmd-a", "backspace"]));

    let (mut guard, _) = asked(&chain, NOW + 1);
    assert!(guard.decide(&minimal(Op::Stop), &facts(), NOW + 2).is_allowed());
    assert!(guard.pending(NOW + 2).is_none(), "the question is taken back");
    assert_eq!(denied(guard.decide(&chain, &facts(), NOW + 3)), Reason::LeaseEnded);

    let (mut guard, after) = approved(&chain, NOW + 1);
    assert!(guard.decide(&minimal(Op::Stop), &facts(), after).is_allowed());
    assert_eq!(denied(guard.decide(&chain, &facts(), after + 1)), Reason::LeaseEnded, "the old lease does not work after Stop");
    guard.give(Grant { lease: "lease-2".into(), ttl: MOST_LEASE_MS, ..grant() }, after + 2).expect("a new lease is given");
    let again = with(chain, "lease", json!("lease-2"));
    assert_eq!(denied(guard.decide(&again, &facts(), after + 3)), Reason::ApprovalNeeded, "the yes did not outlive the lease");
}

/// Keys that write over everything that is selected: a select-all, and then a key that puts something where the cursor is, in any case, held with what does not make a
/// command of it, and a paste.
const OVERWRITES: &[&[&str]] = &[
    &["cmd-a", "h"],
    &["ctrl-a", "H"],
    &["cmd-a", "shift-h"],
    &["cmd-a", "7"],
    &["cmd-a", "space"],
    &["cmd-a", "comma"],
    &["cmd-a", "tab"],
    &["cmd-a", "return"],
    &["cmd-a", "cmd-v"],
    &["ctrl-a", "ctrl-v"],
    &["Command+A", "Command+V"],
    &["cmd-a", "alt-e"],
    &["cmd-a", "left", "h"],
    &["a", "cmd-a", "h"],
];

/// Keys that write over nothing even when everything is selected: a copy, a save, a motion, a screenshot, a function key, an escape, a select-all again.
const WRITES_NOTHING: &[&[&str]] = &[
    &["cmd-a", "cmd-c"],
    &["cmd-a", "cmd-s"],
    &["cmd-a", "left"],
    &["cmd-a", "shift-right"],
    &["cmd-a", "pagedown"],
    &["cmd-a", "cmd-shift-4"],
    &["cmd-a", "f5"],
    &["cmd-a", "esc"],
    &["cmd-a", "cmd-a"],
    &["h", "cmd-a"],
    &["cmd-v", "cmd-a"],
];

#[test]
fn keys_that_write_over_everything_selected_are_a_delete_and_the_same_keys_without_a_select_all_are_not() {
    for chain in OVERWRITES {
        assert_eq!(risk_of_keys(chain), Some(Risk::Delete), "{chain:?}");
    }
    for chain in WRITES_NOTHING {
        assert_eq!(risk_of_keys(chain), None, "{chain:?}");
    }
    // Writing where nothing was selected is writing.
    for alone in [&["h"][..], &["7"], &["space"], &["tab"], &["cmd-v"], &["ctrl-v"], &["shift-h"], &["alt-e"]] {
        assert_eq!(risk_of_keys(alone), None, "{alone:?}");
    }
    assert_eq!(risk_of_keys(&["return"]), Some(Risk::Send), "a return still sends, and is no delete");
    // A key that sends and writes over is asked about as the graver of the two.
    assert_eq!(risk_of_keys(&["cmd-a", "return"]), Some(Risk::Delete));
}

#[test]
fn keys_that_write_over_everything_selected_ask_and_are_done_once_for_each_yes() {
    for chain in OVERWRITES {
        let mut guard = held_long();
        let request = doing(Op::Act, keys(chain));
        assert_eq!(denied(guard.decide(&request, &facts(), NOW + 1)), Reason::ApprovalNeeded, "{chain:?}");
        assert_eq!(guard.pending(NOW + 1).map(|ask| ask.risk), Some(Risk::Delete), "{chain:?}");
    }
    let request = doing(Op::Act, keys(&["cmd-a", "cmd-v"]));
    let (mut guard, after) = approved(&request, NOW + 1);
    done(&mut guard, &request, after);
    assert_eq!(denied(guard.decide(&request, &facts(), after + 1)), Reason::ApprovalNeeded, "the yes is used up by the doing");
}

#[test]
fn text_typed_over_everything_that_an_earlier_request_selected_asks_as_a_delete_does_and_is_done_once_for_each_yes() {
    for select in ["cmd-a", "ctrl-a", "Command+A"] {
        let mut guard = held_long();
        let typing = doing(Op::Act, json!({ "kind": "type", "text": "hello" }));
        // Before anything is selected, writing is writing.
        assert!(guard.decide(&typing, &facts(), NOW + 1).is_allowed(), "{select}: nothing is selected yet");

        done(&mut guard, &doing(Op::Act, keys(&[select])), NOW + 2);
        assert_eq!(denied(guard.decide(&typing, &facts(), NOW + 3)), Reason::ApprovalNeeded, "{select}");
        let ask = guard.pending(NOW + 3).expect("the person is asked");
        assert_eq!(ask.risk, Risk::Delete, "{select}");

        guard.approve(ask.id, Channel::Screen, NOW + 4).expect("the person says yes");
        done(&mut guard, &typing, NOW + 5);
        assert_eq!(denied(guard.decide(&typing, &facts(), NOW + 6)), Reason::ApprovalNeeded, "{select}: the yes is used up by the doing");
    }
}

#[test]
fn text_with_a_return_typed_over_a_selection_is_asked_about_as_the_graver_thing() {
    let mut guard = held_long();
    done(&mut guard, &doing(Op::Act, keys(&["cmd-a"])), NOW + 1);
    let typing = doing(Op::Act, json!({ "kind": "type", "text": "hello\n" }));
    assert_eq!(denied(guard.decide(&typing, &facts(), NOW + 2)), Reason::ApprovalNeeded);
    assert_eq!(guard.pending(NOW + 2).map(|ask| ask.risk), Some(Risk::Delete), "it sends, and it takes the place of what is selected: the graver is the question");
}

#[test]
fn a_selection_holds_no_typing_against_it_in_another_run_of_the_app_or_after_a_delete_took_it_away() {
    // Another run of the app has nothing that this one selected.
    let mut guard = held_long();
    done(&mut guard, &doing(Op::Act, keys(&["ctrl-a"])), NOW + 1);
    assert!(guard.decide(&minimal(Op::Stop), &facts(), NOW + 2).is_allowed());
    guard.give(Grant { lease: "lease-3".into(), identity: "run-2".into(), ttl: MOST_LEASE_MS, ..grant() }, NOW + 3).expect("a new lease is given");
    let host = host_with(|window| window.identity = "run-2".into());
    let typing = with(doing(Op::Act, json!({ "kind": "type", "text": "hello" })), "lease", json!("lease-3"));
    assert!(guard.decide(&typing, &host, NOW + 4).is_allowed());

    // A key that deleted what was selected leaves nothing to write over.
    let mut guard = held_long();
    done(&mut guard, &doing(Op::Act, keys(&["cmd-a"])), NOW + 1);
    done_with_a_yes(&mut guard, &doing(Op::Act, keys(&["backspace"])), NOW + 2);
    let typing = doing(Op::Act, json!({ "kind": "type", "text": "hello" }));
    assert!(guard.decide(&typing, &facts(), NOW + 10).is_allowed(), "nothing is selected any more");
}

#[test]
fn keys_that_write_over_what_an_earlier_request_selected_ask_too_and_end_the_selection_when_they_are_done() {
    for over in [&["h"][..], &["space"], &["cmd-v"], &["tab"]] {
        let mut guard = held_long();
        done(&mut guard, &doing(Op::Act, keys(&["cmd-a"])), NOW + 1);
        let request = doing(Op::Act, keys(over));
        assert_eq!(denied(guard.decide(&request, &facts(), NOW + 2)), Reason::ApprovalNeeded, "{over:?}");
        assert_eq!(guard.pending(NOW + 2).map(|ask| ask.risk), Some(Risk::Delete), "{over:?}");

        // The keys went where the keys of the select-all went and took the place of what was selected: what is written next is text again, and so is a delete.
        let ask = guard.pending(NOW + 2).expect("the person is asked");
        guard.approve(ask.id, Channel::Screen, NOW + 3).expect("the person says yes");
        done(&mut guard, &request, NOW + 4);
        assert!(guard.decide(&doing(Op::Act, keys(&["i"])), &facts(), NOW + 5).is_allowed(), "{over:?}: nothing is selected now");
        assert!(guard.decide(&doing(Op::Act, keys(&["backspace"])), &facts(), NOW + 5).is_allowed(), "{over:?}: a bare delete is text again");
    }
}

#[test]
fn a_secret_field_is_never_written_over_with_a_yes_or_without() {
    let secret = found(Target { protected: true, ..Target::plain() });
    let typing = doing(Op::Act, json!({ "kind": "type", "text": "hello" }));
    let mut guard = held_long();
    done(&mut guard, &doing(Op::Act, keys(&["cmd-a"])), NOW + 1);
    for request in [&typing, &doing(Op::Act, keys(&["cmd-a", "h"])), &doing(Op::Act, keys(&["cmd-v"]))] {
        assert_eq!(denied(guard.decide(request, &secret, NOW + 2)), Reason::ProtectedInput);
    }
    assert!(guard.pending(NOW + 2).is_none(), "the person is not asked: it is theirs to type");

    // A yes to the same text in an ordinary field is no yes to it in a secret one.
    let (mut guard, after) = approved(&doing(Op::Act, keys(&["cmd-a", "h"])), NOW + 1);
    assert_eq!(denied(guard.decide(&doing(Op::Act, keys(&["cmd-a", "h"])), &secret, after)), Reason::ProtectedInput);
}
