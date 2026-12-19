//! Everything selected and then deleted: a select-all followed by a key that deletes or cuts asks the person as a delete does, in the keys of one action and in two
//! requests, and so does writing over it (a key that types, a paste, text typed); a secret field refuses every form of it, with a yes or without. A part selected by
//! a motion held with shift is selected as well, and is asked about the same way; once the person has said yes to what takes its place, text is text again. The keys that a
//! text field of a Mac has beside the delete keys (control with `h`, `d` and `k`, and `y` for the paste) are the keys that they are for, in every spelling that is taken.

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

/// Lets `request` through and does it, as a host that cleared it does, and says that it did.
// Mended to a deliberate change: the note of a selection that keys end is taken away by the host's word that they were delivered (`Guard::delivered`), no longer by their being
// cleared, so the host that stands in here gives its word, and every line that follows a `done` still holds as it was. What a host that does not say is held to is in `outcome_tests`.
fn done(guard: &mut Guard, request: &Value, at: Millis) {
    let Verdict::Allow(permit) = guard.decide(request, &facts(), at) else { panic!("{request} was expected to be let through") };
    let step = guard.execute(permit, &facts(), at).unwrap_or_else(|reason| panic!("{request} was not done: {}", reason.code()));
    guard.delivered(step);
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
    // The element that a request names is the agent's word, and keys go to whatever has the keyboard: a click or a move aimed at the element of
    // the select-all, or at another one, is no proof that the selection is gone, and a delete that follows asks.
    // Mended to a deliberate change: text typed over the selection is no longer in this list. It asks the person first, as a delete does, and once they
    // have said yes and it is done it has taken the place of what was selected: that case is `ordinary_typing_after_a_replacement_the_person_agreed_to...`.
    let between = [
        ("a click", json!("click")),
        ("a press", json!("press")),
        ("a scroll", json!({ "kind": "scroll", "lines": 3 })),
        ("a key that moves the cursor", keys(&["left"])),
        ("a key that shrinks the selection", keys(&["shift-left"])),
        ("a key that grows the selection", keys(&["shift-end"])),
        ("a copy", keys(&["cmd-c"])),
        ("a second select-all", keys(&["cmd-a"])),
    ];
    // None of these asks: each is let through, as `done` expects.
    for (what, action) in between {
        for aimed_at in ["ref-3", "ref-9"] {
            let mut guard = held_long();
            done(&mut guard, &doing(Op::Act, keys(&["cmd-a"])), NOW + 1);
            done(&mut guard, &with(doing(Op::Act, action.clone()), "selector", json!(aimed_at)), NOW + 2);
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
    // Everything selected, and a part selected by a motion held with shift: the same two forms of one deletion.
    for selecting in [&["cmd-a", "backspace"][..], &["shift-left", "backspace"]] {
        let chain = doing(Op::Act, keys(selecting));

        let (mut guard, _) = asked(&chain, NOW + 1);
        assert!(guard.decide(&minimal(Op::Stop), &facts(), NOW + 2).is_allowed());
        assert!(guard.pending(NOW + 2).is_none(), "{selecting:?}: the question is taken back");
        assert_eq!(denied(guard.decide(&chain, &facts(), NOW + 3)), Reason::LeaseEnded, "{selecting:?}");

        let (mut guard, after) = approved(&chain, NOW + 1);
        assert!(guard.decide(&minimal(Op::Stop), &facts(), after).is_allowed());
        let old = guard.decide(&chain, &facts(), after + 1);
        assert_eq!(denied(old), Reason::LeaseEnded, "{selecting:?}: the old lease does not work after Stop");
        guard.give(Grant { lease: "lease-2".into(), ttl: MOST_LEASE_MS, ..grant() }, after + 2).expect("a new lease is given");
        let again = with(chain, "lease", json!("lease-2"));
        assert_eq!(denied(guard.decide(&again, &facts(), after + 3)), Reason::ApprovalNeeded, "{selecting:?}: the yes did not outlive the lease");
    }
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

        // Mended to a deliberate change: the text took the place of what was selected, so the same text after it is text again (it used to ask again). The yes is
        // used up all the same: what is selected anew is asked about anew.
        assert!(guard.decide(&typing, &facts(), NOW + 6).is_allowed(), "{select}: nothing is selected after the text went in");
        done(&mut guard, &doing(Op::Act, keys(&[select])), NOW + 7);
        assert_eq!(denied(guard.decide(&typing, &facts(), NOW + 8)), Reason::ApprovalNeeded, "{select}: selected anew, so asked anew");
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

/// Keys that select a part of what has the keyboard by a motion held with shift, and then take it away or write over it: whatever else the motion is held with,
/// in any case, with a motion or a copy between, and after a letter.
const PART_SELECTED_THEN_DESTROYED: &[&[&str]] = &[
    &["shift-left", "backspace"],
    &["shift-right", "bs"],
    &["shift-up", "delete"],
    &["alt-shift-left", "backspace"],
    &["cmd-shift-left", "backspace"],
    &["cmd-shift-up", "cmd-x"],
    &["ctrl-shift-end", "ctrl-x"],
    &["shift-home", "h"],
    &["SHIFT-END", "7"],
    &["Shift+PageDown", "cmd-v"],
    &["shift-up", "shift-up", "space"],
    &["shift-left", "left", "backspace"],
    &["shift-left", "cmd-c", "backspace"],
    &["h", "shift-left", "i"],
    &["cmd-a", "shift-left", "backspace"],
];

/// Keys that destroy nothing though they select or move: a selection with nothing after it that takes it away, a key that only looks like a selection, and a plain
/// motion and then a delete, which is text being written.
const PART_SELECTED_AND_NOT_DESTROYED: &[&[&str]] = &[
    &["shift-left"],
    &["shift-left", "shift-right"],
    &["shift-left", "cmd-c"],
    &["alt-shift-left", "alt-shift-left", "cmd-c"],
    &["shift-left", "cmd-s"],
    &["backspace", "shift-left"],
    &["left", "backspace"],
    &["home", "h"],
    &["shift-tab", "backspace"],
    &["shift-h", "backspace"],
    &["cmd-shift-4", "backspace"],
];

/// What takes away what is selected, or takes its place: the keys that delete, cut, write and paste, and text typed.
fn what_destroys_a_selection() -> Vec<Value> {
    vec![
        keys(&["backspace"]),
        keys(&["bs"]),
        keys(&["cmd-x"]),
        keys(&["ctrl-x"]),
        keys(&["h"]),
        keys(&["space"]),
        keys(&["cmd-v"]),
        keys(&["tab"]),
        json!({ "kind": "type", "text": "hello" }),
    ]
}

#[test]
fn a_motion_held_with_shift_selects_and_a_delete_or_writing_that_follows_it_is_a_delete() {
    for chain in PART_SELECTED_THEN_DESTROYED {
        assert_eq!(risk_of_keys(chain), Some(Risk::Delete), "{chain:?}");
    }
    for chain in PART_SELECTED_AND_NOT_DESTROYED {
        assert_eq!(risk_of_keys(chain), None, "{chain:?}");
    }
    // A move destroys nothing by itself, with shift or without it, and neither does a copy.
    for alone in [&["shift-left"][..], &["shift-right"], &["alt-shift-up"], &["cmd-shift-end"], &["ctrl-shift-pagedown"], &["left"], &["home"], &["pageup"], &["cmd-c"]] {
        assert_eq!(risk_of_keys(alone), None, "{alone:?}");
    }
}

#[test]
fn a_part_selected_and_then_deleted_or_written_over_in_one_action_asks_and_is_done_once_for_each_yes() {
    for chain in PART_SELECTED_THEN_DESTROYED {
        let mut guard = held_long();
        let request = doing(Op::Act, keys(chain));
        assert_eq!(denied(guard.decide(&request, &facts(), NOW + 1)), Reason::ApprovalNeeded, "{chain:?}");
        assert_eq!(guard.pending(NOW + 1).map(|ask| ask.risk), Some(Risk::Delete), "{chain:?}");
    }
    let request = doing(Op::Act, keys(&["shift-left", "backspace"]));
    let (mut guard, after) = approved(&request, NOW + 1);
    done(&mut guard, &request, after);
    assert_eq!(denied(guard.decide(&request, &facts(), after + 1)), Reason::ApprovalNeeded, "the yes is used up by the doing");
}

#[test]
fn a_part_selected_in_a_request_of_its_own_asks_for_what_takes_it_away_or_takes_its_place() {
    for select in ["shift-left", "alt-shift-left", "cmd-shift-up", "shift-end", "ctrl-shift-right", "SHIFT-PAGEDOWN"] {
        let mut guard = held_long();
        // The motion alone only moves: it is let through, and so is what follows it before anything is selected.
        done(&mut guard, &doing(Op::Act, keys(&[select])), NOW + 1);
        for action in what_destroys_a_selection() {
            let request = doing(Op::Act, action);
            assert_eq!(denied(guard.decide(&request, &facts(), NOW + 2)), Reason::ApprovalNeeded, "{select} and then {request}");
            assert_eq!(guard.pending(NOW + 2).map(|ask| ask.risk), Some(Risk::Delete), "{select} and then {request}");
        }
    }
}

#[test]
fn ordinary_typing_after_a_replacement_the_person_agreed_to_is_ordinary_until_something_is_selected_anew() {
    let ordinary = [
        json!({ "kind": "type", "text": "more" }),
        keys(&["i"]),
        keys(&["backspace"]),
        keys(&["cmd-v"]),
        keys(&["left"]),
        keys(&["cmd-c"]),
    ];
    for select in ["shift-left", "cmd-a"] {
        for action in what_destroys_a_selection() {
            let mut guard = held_long();
            done(&mut guard, &doing(Op::Act, keys(&[select])), NOW + 1);
            let request = doing(Op::Act, action);
            assert_eq!(denied(guard.decide(&request, &facts(), NOW + 2)), Reason::ApprovalNeeded, "{select} and then {request}");
            done_with_a_yes(&mut guard, &request, NOW + 3);

            // What was selected is gone: what comes next is text again, and is not asked about.
            for next in &ordinary {
                let next = doing(Op::Act, next.clone());
                assert!(guard.decide(&next, &facts(), NOW + 10).is_allowed(), "{select} and {request}, and then {next}");
            }
            // A part that is selected anew is a new question, and the yes of the first is spent.
            done(&mut guard, &doing(Op::Act, keys(&[select])), NOW + 11);
            let typing = doing(Op::Act, json!({ "kind": "type", "text": "more" }));
            assert!(asks(&mut guard, &typing, &facts(), NOW + 12), "{select} and {request}, selected anew");
        }
    }
}

#[test]
fn moves_and_copies_ask_nothing_and_leave_what_is_selected_for_what_follows() {
    let moves = [
        ("a click", json!("click")),
        ("a press", json!("press")),
        ("a scroll", json!({ "kind": "scroll", "lines": 3 })),
        ("a key that moves the cursor", keys(&["left"])),
        ("a key to the end of the line", keys(&["end"])),
        ("a page up", keys(&["pageup"])),
        ("a key that grows the selection", keys(&["shift-right"])),
        ("a key that grows it by a word", keys(&["alt-shift-right"])),
        ("a copy", keys(&["cmd-c"])),
    ];
    for select in ["shift-left", "cmd-a"] {
        let mut guard = held_long();
        done(&mut guard, &doing(Op::Act, keys(&[select])), NOW + 1);
        for (at, (_, action)) in moves.iter().enumerate() {
            // `done` expects each to be let through: none of them asks.
            done(&mut guard, &doing(Op::Act, action.clone()), NOW + 2 + at as Millis);
        }
        // A move is not taken to end a selection: what destroys it still asks.
        for action in what_destroys_a_selection() {
            let request = doing(Op::Act, action);
            assert!(asks(&mut guard, &request, &facts(), NOW + 50), "{select}, then every move, and then {request}");
        }
    }
}

#[test]
fn moves_with_nothing_selected_and_the_writing_after_them_are_not_asked_about() {
    let mut guard = held_long();
    let steps = [
        keys(&["left"]),
        keys(&["home"]),
        keys(&["pageup"]),
        keys(&["cmd-c"]),
        json!({ "kind": "type", "text": "hello" }),
        keys(&["backspace"]),
        keys(&["h"]),
        keys(&["cmd-v"]),
    ];
    for (at, action) in steps.into_iter().enumerate() {
        done(&mut guard, &doing(Op::Act, action), NOW + 1 + at as Millis);
    }
}

#[test]
fn a_secret_field_is_never_written_over_after_a_selection_by_a_motion_held_with_shift() {
    let secret = found(Target { protected: true, ..Target::plain() });
    let mut guard = held_long();
    done(&mut guard, &doing(Op::Act, keys(&["shift-left"])), NOW + 1);
    let mut refused = what_destroys_a_selection();
    refused.extend([keys(&["shift-left", "backspace"]), keys(&["shift-left"]), keys(&["cmd-a", "h"])]);
    for action in refused {
        let request = doing(Op::Act, action);
        assert_eq!(denied(guard.decide(&request, &secret, NOW + 2)), Reason::ProtectedInput, "{request}");
    }
    assert!(guard.pending(NOW + 2).is_none(), "the person is not asked: it is theirs to type");
    let typing_a_secret = Facts { protected_input: true, ..facts() };
    let chain = doing(Op::Act, keys(&["shift-left", "backspace"]));
    assert_eq!(denied(guard.decide(&chain, &typing_a_secret, NOW + 3)), Reason::ProtectedInput);

    // A yes to the same keys in an ordinary field is no yes to a secret one.
    let (mut guard, after) = approved(&chain, NOW + 1);
    assert_eq!(denied(guard.decide(&chain, &secret, after)), Reason::ProtectedInput);
    assert!(guard.decide(&chain, &facts(), after + 1).is_allowed(), "the yes is still good for the field that was asked about");

    // A part that was selected in an ordinary field is not written over in a secret one by a request of its own.
    let mut guard = held_long();
    done(&mut guard, &doing(Op::Act, keys(&["shift-left"])), NOW + 1);
    let typing = doing(Op::Act, json!({ "kind": "type", "text": "hello" }));
    assert_eq!(denied(guard.decide(&typing, &secret, NOW + 2)), Reason::ProtectedInput);
}

#[test]
fn a_part_selected_by_a_motion_held_with_shift_stays_the_windows_after_the_lease_and_is_not_another_runs() {
    let mut guard = held_long();
    done(&mut guard, &doing(Op::Act, keys(&["shift-left"])), NOW + 1);
    assert!(guard.decide(&minimal(Op::Stop), &facts(), NOW + 2).is_allowed());

    // The person says yes again, to the same window of the same run: what was selected is still selected.
    guard.give(Grant { lease: "lease-2".into(), ttl: MOST_LEASE_MS, ..grant() }, NOW + 3).expect("a new lease is given");
    let typing = with(doing(Op::Act, json!({ "kind": "type", "text": "hello" })), "lease", json!("lease-2"));
    assert_eq!(denied(guard.decide(&typing, &facts(), NOW + 4)), Reason::ApprovalNeeded);

    // Another run of the app has nothing that this one selected.
    let mut guard = held_long();
    done(&mut guard, &doing(Op::Act, keys(&["shift-left"])), NOW + 1);
    assert!(guard.decide(&minimal(Op::Stop), &facts(), NOW + 2).is_allowed());
    guard.give(Grant { lease: "lease-3".into(), identity: "run-2".into(), ttl: MOST_LEASE_MS, ..grant() }, NOW + 3).expect("a new lease is given");
    let host = host_with(|window| window.identity = "run-2".into());
    let typing = with(doing(Op::Act, json!({ "kind": "type", "text": "hello" })), "lease", json!("lease-3"));
    assert!(guard.decide(&typing, &host, NOW + 4).is_allowed());
}

#[test]
fn a_selection_in_one_window_is_not_forgotten_when_something_is_done_in_another() {
    for select in ["cmd-a", "shift-left"] {
        let mut guard = held_long();
        done(&mut guard, &doing(Op::Act, keys(&[select])), NOW + 1);
        assert!(guard.decide(&minimal(Op::Stop), &facts(), NOW + 2).is_allowed());

        // The person lends another window, and things are done there: that says nothing of what is selected in the first.
        let second = Grant { lease: "lease-2".into(), window: "window-2".into(), ttl: MOST_LEASE_MS, ..grant() };
        guard.give(second, NOW + 3).expect("a new lease is given");
        let elsewhere = host_with(|window| window.id = "window-2".into());
        for action in [json!("press"), keys(&["h"]), json!({ "kind": "type", "text": "hello" })] {
            let request = with(with(doing(Op::Act, action), "lease", json!("lease-2")), "window", json!("window-2"));
            let Verdict::Allow(permit) = guard.decide(&request, &elsewhere, NOW + 4) else { panic!("{request} was expected to be let through") };
            guard.execute(permit, &elsewhere, NOW + 4).expect("it is done");
        }
        let stop = with(minimal(Op::Stop), "lease", json!("lease-2"));
        assert!(guard.decide(&stop, &elsewhere, NOW + 5).is_allowed());

        // The first window is lent again: what was selected there is still selected.
        guard.give(Grant { lease: "lease-3".into(), ttl: MOST_LEASE_MS, ..grant() }, NOW + 6).expect("a new lease is given");
        for action in what_destroys_a_selection() {
            let request = with(doing(Op::Act, action), "lease", json!("lease-3"));
            assert!(asks(&mut guard, &request, &facts(), NOW + 7), "{select}, another window worked, and then {request}");
        }
    }
}

// ---- the keys that a text field of a Mac has beside Backspace, Delete, cut and paste ---------------------------------------------------------------------------

/// The keys that delete by control, in the spellings that the boundary takes: the three letters, either word for control, either sign, any case, and with other words
/// held with them.
const DELETING_BY_CONTROL: &[&str] = &[
    "ctrl-h",
    "ctrl-d",
    "ctrl-k",
    "CTRL-H",
    "Ctrl+D",
    "control-k",
    "Control+H",
    "control+d",
    "ctrl-shift-k",
    "shift-ctrl-d",
    "alt-ctrl-h",
    "cmd-ctrl-d",
    "ctrl+alt+shift-h",
];

/// The key that puts back what `k` took out, which is a paste of the other kind, in the same spellings.
const PASTING_BY_CONTROL: &[&str] = &["ctrl-y", "CTRL-Y", "control+y", "Ctrl+Y", "ctrl-shift-y", "alt-ctrl-y"];

/// Every one of them: each takes away what is selected or takes its place.
fn by_control() -> impl Iterator<Item = &'static str> {
    DELETING_BY_CONTROL.iter().chain(PASTING_BY_CONTROL.iter()).copied()
}

/// Lets `request` through and does it for the host `host`, which is the one of the window that it is for, and says that it did.
// Mended to a deliberate change, as `done` is: the host gives its word that what it cleared was delivered.
fn done_in(guard: &mut Guard, request: &Value, host: &Facts, at: Millis) {
    let Verdict::Allow(permit) = guard.decide(request, host, at) else { panic!("{request} was expected to be let through") };
    let step = guard.execute(permit, host, at).unwrap_or_else(|reason| panic!("{request} was not done: {}", reason.code()));
    guard.delivered(step);
}

#[test]
fn control_with_h_d_k_or_y_is_a_delete_after_a_selection_and_is_not_one_before_it() {
    for key in by_control() {
        for select in ["cmd-a", "ctrl-a", "shift-left", "alt-shift-end", "cmd-shift-up"] {
            assert_eq!(risk_of_keys(&[select, key]), Some(Risk::Delete), "{select} and then {key}");
            assert_eq!(risk_of_keys(&[select, "cmd-c", "left", key]), Some(Risk::Delete), "{select}, a copy and a move, and then {key}");
        }
        assert_eq!(risk_of_keys(&["cmd-a", key]), risk_of_keys(&["cmd-a", "backspace"]), "{key} asks what Backspace asks");
        // Nothing selected: it is a key that writes, as the bare delete keys are, and it is not asked about.
        for chain in [&[key][..], &["left", key], &["cmd-c", key], &["h", key], &[key, "cmd-a"], &[key, key], &["shift-tab", key]] {
            assert_eq!(risk_of_keys(chain), None, "{chain:?}");
        }
    }
}

#[test]
fn control_keys_that_delete_ask_in_a_request_of_their_own_and_after_the_yes_what_comes_next_is_text_again() {
    for key in by_control() {
        for select in ["cmd-a", "ctrl-a", "Command+A", "shift-left", "alt-shift-right"] {
            let mut guard = held_long();
            // The selection alone only selects, and a move or a copy after it asks nothing.
            for (at, step) in [select, "left", "cmd-c"].into_iter().enumerate() {
                done(&mut guard, &doing(Op::Act, keys(&[step])), NOW + 1 + at as Millis);
            }
            let request = doing(Op::Act, keys(&[key]));
            assert_eq!(denied(guard.decide(&request, &facts(), NOW + 10)), Reason::ApprovalNeeded, "{select} and then {key}");
            assert_eq!(guard.pending(NOW + 10).map(|ask| ask.risk), Some(Risk::Delete), "{select} and then {key}");
            done_with_a_yes(&mut guard, &request, NOW + 11);

            // The keys took what was selected away or took its place, as the delete keys do: what comes next is text again, and the yes is spent.
            for next in [keys(&["backspace"]), keys(&["i"]), json!({ "kind": "type", "text": "more" }), keys(&[key])] {
                let next = doing(Op::Act, next);
                assert!(guard.decide(&next, &facts(), NOW + 20).is_allowed(), "{select}, {key}, and then {next}");
            }
            done(&mut guard, &doing(Op::Act, keys(&[select])), NOW + 21);
            assert!(asks(&mut guard, &request, &facts(), NOW + 22), "{select} anew, and then {key} anew");
        }
    }
}

#[test]
fn control_keys_that_delete_ask_in_the_keys_of_one_action_and_are_done_once_for_each_yes() {
    for key in by_control() {
        for select in ["cmd-a", "shift-end"] {
            let mut guard = held_long();
            let request = doing(Op::Act, keys(&[select, key]));
            assert_eq!(denied(guard.decide(&request, &facts(), NOW + 1)), Reason::ApprovalNeeded, "{select} and {key}");
            assert_eq!(guard.pending(NOW + 1).map(|ask| ask.risk), Some(Risk::Delete), "{select} and {key}");
        }
    }
    let request = doing(Op::Act, keys(&["cmd-a", "ctrl-k"]));
    let (mut guard, after) = approved(&request, NOW + 1);
    done(&mut guard, &request, after);
    assert_eq!(denied(guard.decide(&request, &facts(), after + 1)), Reason::ApprovalNeeded, "the yes is used up by the doing");
}

#[test]
fn a_yes_to_one_control_key_is_no_yes_to_another_key_that_deletes() {
    for asked_for in ["ctrl-k", "ctrl-h", "ctrl-y"] {
        let mut guard = held_long();
        done(&mut guard, &doing(Op::Act, keys(&["cmd-a"])), NOW + 1);
        let request = doing(Op::Act, keys(&[asked_for]));
        assert_eq!(denied(guard.decide(&request, &facts(), NOW + 2)), Reason::ApprovalNeeded, "{asked_for}");
        let ask = guard.pending(NOW + 2).expect("the person is asked");
        guard.approve(ask.id, Channel::Screen, NOW + 3).expect("the person says yes");
        for other in ["ctrl-h", "ctrl-d", "ctrl-k", "ctrl-y", "backspace", "cmd-x", "cmd-v", "h"].into_iter().filter(|other| *other != asked_for) {
            let another = doing(Op::Act, keys(&[other]));
            assert_eq!(denied(guard.decide(&another, &facts(), NOW + 4)), Reason::ApprovalNeeded, "a yes to {asked_for} is no yes to {other}");
        }
    }
}

#[test]
fn a_replay_of_control_keys_asks_as_a_request_does_and_a_new_run_has_no_selection_of_the_old_one() {
    for key in by_control() {
        for select in ["cmd-a", "shift-left"] {
            let mut guard = held_long();
            let request = doing(Op::Replay, keys(&[select, key]));
            assert_eq!(denied(guard.decide(&request, &facts(), NOW + 1)), Reason::ApprovalNeeded, "{select} and {key}");
            assert_eq!(guard.pending(NOW + 1).map(|ask| ask.risk), Some(Risk::Delete), "{select} and {key}");
        }

        // What an earlier run selected is not selected in the new one that the replay is made in: nothing was seen, and nothing is asked.
        let mut guard = held_long();
        done(&mut guard, &doing(Op::Act, keys(&["cmd-a"])), NOW + 1);
        assert!(guard.decide(&minimal(Op::Stop), &facts(), NOW + 2).is_allowed());
        guard.give(Grant { lease: "lease-3".into(), identity: "run-2".into(), ttl: MOST_LEASE_MS, ..grant() }, NOW + 3).expect("a new lease is given");
        let host = host_with(|window| window.identity = "run-2".into());
        let replay = with(doing(Op::Replay, keys(&[key])), "lease", json!("lease-3"));
        assert!(guard.decide(&replay, &host, NOW + 4).is_allowed(), "{key}: the new run has nothing selected");
    }
}

#[test]
fn control_keys_ask_in_the_window_that_was_selected_in_and_not_in_another_that_was_lent_between() {
    for key in by_control() {
        for select in ["cmd-a", "shift-left"] {
            let mut guard = held_long();
            done(&mut guard, &doing(Op::Act, keys(&[select])), NOW + 1);
            assert!(guard.decide(&minimal(Op::Stop), &facts(), NOW + 2).is_allowed());

            // The person lends another window. Nothing is selected there, as far as anyone has seen: the key is let through, and so is a selection and a delete of
            // its own, which asks and is done with a yes. None of that says anything of the first window.
            let second = Grant { lease: "lease-2".into(), window: "window-2".into(), ttl: MOST_LEASE_MS, ..grant() };
            guard.give(second, NOW + 3).expect("a new lease is given");
            let elsewhere = host_with(|window| window.id = "window-2".into());
            let there = |action: Value| with(with(doing(Op::Act, action), "lease", json!("lease-2")), "window", json!("window-2"));
            done_in(&mut guard, &there(keys(&[key])), &elsewhere, NOW + 4);
            let chain = there(keys(&["cmd-a", key]));
            assert_eq!(denied(guard.decide(&chain, &elsewhere, NOW + 5)), Reason::ApprovalNeeded, "{select}, and then {key} in another window");
            let ask = guard.pending(NOW + 5).expect("the person is asked");
            guard.approve(ask.id, Channel::Screen, NOW + 6).expect("the person says yes");
            done_in(&mut guard, &chain, &elsewhere, NOW + 7);
            let stop = with(minimal(Op::Stop), "lease", json!("lease-2"));
            assert!(guard.decide(&stop, &elsewhere, NOW + 8).is_allowed());

            // The first window is lent again: what was selected there is still selected, and the key asks.
            guard.give(Grant { lease: "lease-3".into(), ttl: MOST_LEASE_MS, ..grant() }, NOW + 9).expect("a new lease is given");
            let request = with(doing(Op::Act, keys(&[key])), "lease", json!("lease-3"));
            assert!(asks(&mut guard, &request, &facts(), NOW + 10), "{select}, another window worked, and then {key}");
        }
    }
}

#[test]
fn a_secret_field_is_never_deleted_or_written_over_by_control_keys_with_a_yes_or_without() {
    let secret = found(Target { protected: true, ..Target::plain() });
    for key in by_control() {
        let mut guard = held_long();
        done(&mut guard, &doing(Op::Act, keys(&["cmd-a"])), NOW + 1);
        for request in [doing(Op::Act, keys(&[key])), doing(Op::Act, keys(&["cmd-a", key])), doing(Op::Act, keys(&["shift-left", key]))] {
            assert_eq!(denied(guard.decide(&request, &secret, NOW + 2)), Reason::ProtectedInput, "{key}");
        }
        assert!(guard.pending(NOW + 2).is_none(), "{key}: the person is not asked: it is theirs to type");

        // A yes to the same keys in an ordinary field is no yes to a secret one.
        let chain = doing(Op::Act, keys(&["cmd-a", key]));
        let (mut guard, after) = approved(&chain, NOW + 1);
        assert_eq!(denied(guard.decide(&chain, &secret, after)), Reason::ProtectedInput, "{key}");
        assert!(guard.decide(&chain, &facts(), after + 1).is_allowed(), "{key}: the yes is still good for the field that was asked about");
    }
}

/// Keys that copy, move or only select: none of them takes anything away, and none of them is asked about when something is selected.
const COPIES_AND_MOVES: &[&str] = &[
    "cmd-c", "ctrl-c", "left", "right", "up", "down", "home", "end", "pageup", "pagedown", "cmd-left", "alt-right", "cmd-up", "ctrl-e", "ctrl-b", "ctrl-f", "ctrl-n",
    "ctrl-p", "shift-left", "alt-shift-right", "cmd-shift-end", "cmd-a", "ctrl-a", "cmd-s", "esc", "f5", "cmd-shift-4",
];

#[test]
fn a_copy_and_the_moves_ask_nothing_when_something_is_selected_and_leave_it_selected_for_the_control_keys() {
    for select in ["cmd-a", "shift-left"] {
        let mut guard = held_long();
        done(&mut guard, &doing(Op::Act, keys(&[select])), NOW + 1);
        for (at, key) in COPIES_AND_MOVES.iter().enumerate() {
            // `done` expects each to be let through: none of them asks.
            done(&mut guard, &doing(Op::Act, keys(&[key])), NOW + 2 + at as Millis);
        }
        for key in by_control() {
            let request = doing(Op::Act, keys(&[key]));
            assert!(asks(&mut guard, &request, &facts(), NOW + 100), "{select}, then every copy and move, and then {key}");
        }
    }
    for key in COPIES_AND_MOVES {
        assert_eq!(risk_of_keys(&["cmd-a", key]), None, "a select-all and then {key}");
        assert_eq!(risk_of_keys(&["shift-left", key]), None, "a motion with shift and then {key}");
    }
}

#[test]
fn a_press_a_click_or_a_scroll_neither_makes_a_selection_nor_ends_one_for_the_control_keys() {
    let pointing = [("a press", json!("press")), ("a click", json!("click")), ("a scroll", json!({ "kind": "scroll", "lines": 3 }))];
    for key in by_control() {
        for (what, action) in &pointing {
            for aimed_at in ["ref-3", "ref-9"] {
                let aimed = with(doing(Op::Act, action.clone()), "selector", json!(aimed_at));
                // Something is selected: it is selected after it, whatever the request is aimed at, and the key asks.
                let mut guard = held_long();
                done(&mut guard, &doing(Op::Act, keys(&["cmd-a"])), NOW + 1);
                done(&mut guard, &aimed, NOW + 2);
                assert!(asks(&mut guard, &doing(Op::Act, keys(&[key])), &facts(), NOW + 3), "{what} at {aimed_at}, and then {key}");

                // Nothing was seen to be selected: nothing is, as far as the guard can tell, and the key is not asked about.
                let mut guard = held_long();
                done(&mut guard, &aimed, NOW + 2);
                assert!(guard.decide(&doing(Op::Act, keys(&[key])), &facts(), NOW + 3).is_allowed(), "{what} at {aimed_at}, and then {key}: no selection was seen");
            }
        }
    }
}

#[test]
fn the_control_characters_of_those_keys_are_not_text_and_names_of_other_systems_are_not_keys() {
    // A control character typed is a key of its own, and a key that the boundary does not have is refused, so neither can stand in for the keys above.
    let mut guard = held_long();
    done(&mut guard, &doing(Op::Act, keys(&["cmd-a"])), NOW + 1);
    for text in ["\u{8}", "\u{4}", "\u{b}", "\u{19}", "\u{7f}", "a\u{8}", "\u{8}a"] {
        let typing = doing(Op::Act, json!({ "kind": "type", "text": text }));
        assert_eq!(denied(guard.decide(&typing, &facts(), NOW + 2)), Reason::Bad(Field::Action), "{text:?}");
    }
    let unknown = [
        "insert", "shift-insert", "ctrl-insert", "cmd-insert", "fn-delete", "fn-backspace", "kp_delete", "numpaddelete", "backwarddelete", "forward-delete", "rubout",
        "erase", "kill", "yank", "cut", "paste", "clear", "ctrl-backspace-", "ctrl--h", "ctrl-",
    ];
    for key in unknown {
        let given = doing(Op::Act, keys(&[key]));
        assert_eq!(Request::parse(&given).err(), Some(Reason::Bad(Field::Action)), "{key}");
        assert_eq!(denied(guard.decide(&given, &facts(), NOW + 3)), Reason::Bad(Field::Action), "{key}");
    }
}
