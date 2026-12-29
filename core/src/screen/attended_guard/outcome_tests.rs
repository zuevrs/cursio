//! What the guard keeps of a selection when the host did not do what it cleared. The guard clears keys before the host makes them, so a delete that failed, was dropped when the person
//! took over, or was never answered for has ended nothing: the note of the selection stays, what follows asks again and needs a yes of its own, and only the host's word that the keys that end
//! a selection were delivered takes the note away. A word that is late, or is for another window, another run or another guard, takes away nothing that it was not for.

use super::rig::*;
use super::*;
use serde_json::json;

/// Lets `request` through and clears it for the host `host`, as a host does before it makes it, and gives the right back: the host has not made it yet.
fn cleared_for(guard: &mut Guard, request: &Value, host: &Facts, at: Millis) -> Cleared {
    let Verdict::Allow(permit) = guard.decide(request, host, at) else { panic!("{request} was expected to be let through") };
    guard.execute(permit, host, at).unwrap_or_else(|reason| panic!("{request} was not cleared: {}", reason.code()))
}

/// The same for the window of the lease.
fn cleared(guard: &mut Guard, request: &Value, at: Millis) -> Cleared {
    cleared_for(guard, request, &facts(), at)
}

/// Lets `request` through, clears it and has the host make it, with its word that it did.
fn done(guard: &mut Guard, request: &Value, at: Millis) {
    let step = cleared(guard, request, at);
    guard.delivered(step);
}

/// The person is asked about `request` and says yes, and it is cleared for the window of the lease; the host has not made it yet.
fn cleared_with_a_yes(guard: &mut Guard, request: &Value, at: Millis) -> Cleared {
    assert_eq!(denied(guard.decide(request, &facts(), at)), Reason::ApprovalNeeded, "{request} was expected to ask");
    let ask = guard.pending(at).expect("the person is asked");
    guard.approve(ask.id, Channel::Screen, at + 1).expect("the person says yes");
    cleared(guard, request, at + 2)
}

fn asks(guard: &mut Guard, request: &Value, at: Millis) -> bool {
    matches!(guard.decide(request, &facts(), at), Verdict::Deny(Reason::ApprovalNeeded))
}

fn typing(text: &str) -> Value {
    doing(Op::Act, json!({ "kind": "type", "text": text }))
}

fn pressing(list: &[&str]) -> Value {
    doing(Op::Act, keys(list))
}

/// A guard where everything is selected in the window of the lease, as a select-all that was done left it.
fn with_everything_selected() -> Guard {
    let mut guard = held_long();
    done(&mut guard, &pressing(&["cmd-a"]), NOW + 1);
    guard
}

/// What takes away what is selected, or takes its place.
fn what_destroys() -> Vec<Value> {
    vec![pressing(&["backspace"]), pressing(&["cmd-x"]), pressing(&["h"]), typing("hello")]
}

#[test]
fn a_delete_that_was_cleared_and_never_done_leaves_the_selection_noted() {
    let mut guard = with_everything_selected();
    // The person said yes to the delete and the guard cleared it; the host failed it, or the person took over before it went out, and let go of it without a word.
    drop(cleared_with_a_yes(&mut guard, &pressing(&["backspace"]), NOW + 2));
    for next in what_destroys() {
        assert!(asks(&mut guard, &next, NOW + 10), "the text is still selected, so {next} asks");
        assert_eq!(guard.pending(NOW + 10).map(|ask| ask.risk), Some(Risk::Delete), "{next}");
    }
}

#[test]
fn the_yes_that_a_delete_used_is_not_given_back_when_it_was_not_done() {
    let mut guard = with_everything_selected();
    let delete = pressing(&["backspace"]);
    drop(cleared_with_a_yes(&mut guard, &delete, NOW + 2));
    // The same delete asks again, and a replacement asks for a yes of its own: the yes that was said was for that delete, and it is used up.
    assert!(asks(&mut guard, &delete, NOW + 10));
    assert!(asks(&mut guard, &typing("hello"), NOW + 11));
    assert!(asks(&mut guard, &typing("hello"), NOW + 12), "and nothing was agreed to meanwhile");
}

#[test]
fn a_retry_that_the_person_agrees_to_and_the_host_does_ends_the_selection_and_nothing_before_that_does() {
    let mut guard = with_everything_selected();
    let delete = pressing(&["backspace"]);
    drop(cleared_with_a_yes(&mut guard, &delete, NOW + 2));
    let retry = cleared_with_a_yes(&mut guard, &delete, NOW + 10);
    // Cleared a second time and not yet done: the selection stays noted until the host says that the keys went out.
    assert!(asks(&mut guard, &typing("hello"), NOW + 20));
    guard.delivered(retry);
    for next in what_destroys() {
        assert!(guard.decide(&next, &facts(), NOW + 21).is_allowed(), "nothing is selected any more, so {next} is text again");
    }
}

#[test]
fn a_replacement_that_was_cleared_and_never_done_does_not_end_the_selection_and_one_that_was_done_does() {
    let mut guard = with_everything_selected();
    let text = typing("hello");
    drop(cleared_with_a_yes(&mut guard, &text, NOW + 2));
    assert!(asks(&mut guard, &text, NOW + 10), "the text went nowhere: what was selected is still selected");
    for next in what_destroys() {
        assert!(asks(&mut guard, &next, NOW + 11), "{next}");
    }
    let replacement = cleared_with_a_yes(&mut guard, &text, NOW + 20);
    guard.delivered(replacement);
    assert!(guard.decide(&typing("more"), &facts(), NOW + 30).is_allowed(), "it took the place of what was selected: what is typed next is text");
}

#[test]
fn keys_of_one_action_that_select_and_delete_leave_an_earlier_selection_noted_until_they_are_done() {
    let mut guard = held_long();
    done(&mut guard, &pressing(&["shift-left"]), NOW + 1);
    let chain = pressing(&["cmd-a", "backspace"]);
    drop(cleared_with_a_yes(&mut guard, &chain, NOW + 2));
    assert!(asks(&mut guard, &pressing(&["backspace"]), NOW + 10), "the chain was never done: the part that was selected before it is still selected");
    let again = cleared_with_a_yes(&mut guard, &chain, NOW + 20);
    guard.delivered(again);
    assert!(guard.decide(&pressing(&["backspace"]), &facts(), NOW + 30).is_allowed());
}

#[test]
fn a_selection_that_was_cleared_and_never_made_is_noted_all_the_same() {
    // The other way round is the careful way: a question that was not needed costs a press, and one that was left out costs the text.
    for select in ["cmd-a", "ctrl-a", "shift-left", "shift-end"] {
        let mut guard = held_long();
        drop(cleared(&mut guard, &pressing(&[select]), NOW + 1));
        assert!(asks(&mut guard, &pressing(&["backspace"]), NOW + 2), "{select}");
    }
}

#[test]
fn a_word_for_a_step_that_ended_no_selection_takes_no_note_away() {
    let mut guard = with_everything_selected();
    // Each of these leaves what was selected as it was, and the host says that it made every one.
    let leaving = [pressing(&["cmd-a"]), pressing(&["shift-left"]), pressing(&["left"]), pressing(&["cmd-c"]), doing(Op::Act, json!("press")), doing(Op::Act, json!("click"))];
    for (at, step) in leaving.iter().enumerate() {
        done(&mut guard, step, NOW + 2 + at as Millis);
    }
    for next in what_destroys() {
        assert!(asks(&mut guard, &next, NOW + 20), "{next}");
    }
    // And a delete in a window that has no note is text, whatever is said of it.
    let mut empty = held_long();
    done(&mut empty, &pressing(&["backspace"]), NOW + 1);
    assert!(empty.decide(&pressing(&["backspace"]), &facts(), NOW + 2).is_allowed());
}

#[test]
fn a_late_word_for_a_delete_takes_nothing_away_once_later_keys_selected_again() {
    let mut guard = with_everything_selected();
    let delete = cleared_with_a_yes(&mut guard, &pressing(&["backspace"]), NOW + 2);
    done(&mut guard, &pressing(&["shift-left"]), NOW + 10);
    guard.delivered(delete);
    assert!(asks(&mut guard, &pressing(&["backspace"]), NOW + 20), "what the later keys selected is not what the earlier delete took away");
}

#[test]
fn a_word_that_comes_after_the_lease_ended_ends_the_note_of_its_window_and_a_silence_keeps_it() {
    let again = |guard: &mut Guard| {
        assert!(guard.decide(&minimal(Op::Stop), &facts(), NOW + 10).is_allowed(), "the person takes the lease back while the keys are under way");
        guard.give(Grant { lease: "lease-2".into(), ttl: MOST_LEASE_MS, ..grant() }, NOW + 11).expect("a new lease is given");
        with(typing("hello"), "lease", json!("lease-2"))
    };

    let mut guard = with_everything_selected();
    let delete = cleared_with_a_yes(&mut guard, &pressing(&["backspace"]), NOW + 2);
    let text = again(&mut guard);
    guard.delivered(delete);
    assert!(guard.decide(&text, &facts(), NOW + 12).is_allowed(), "the keys went out, so the window has nothing selected for the lease that comes after");

    let mut guard = with_everything_selected();
    drop(cleared_with_a_yes(&mut guard, &pressing(&["backspace"]), NOW + 2));
    let text = again(&mut guard);
    assert_eq!(denied(guard.decide(&text, &facts(), NOW + 12)), Reason::ApprovalNeeded, "no word came, and the note outlives the lease as it always did");
}

#[test]
fn what_is_said_of_one_window_or_run_leaves_the_notes_of_the_others() {
    // The first window is lent again after another is worked: the grant, the host and the window that the request names, for each way that it can be another.
    type Change = (&'static str, fn(&mut Grant), fn(&mut WindowFacts), &'static str);
    let elsewhere: [Change; 2] = [
        ("another window", |grant| grant.window = "window-2".into(), |window| window.id = "window-2".into(), "window-2"),
        ("another run of the app", |grant| grant.identity = "run-2".into(), |window| window.identity = "run-2".into(), WINDOW),
    ];
    for (what, in_grant, in_window, named) in elsewhere {
        let mut guard = with_everything_selected();
        drop(cleared_with_a_yes(&mut guard, &pressing(&["backspace"]), NOW + 2));
        assert!(guard.decide(&minimal(Op::Stop), &facts(), NOW + 10).is_allowed());

        let mut second = Grant { lease: "lease-2".into(), ttl: MOST_LEASE_MS, ..grant() };
        in_grant(&mut second);
        guard.give(second, NOW + 11).expect("a new lease is given");
        let host = host_with(in_window);
        let there = |request: Value| with(with(request, "lease", json!("lease-2")), "window", json!(named));
        // There, everything is selected and deleted, and the host says that it was.
        let step = cleared_for(&mut guard, &there(pressing(&["cmd-a"])), &host, NOW + 12);
        guard.delivered(step);
        let delete = there(pressing(&["backspace"]));
        assert_eq!(denied(guard.decide(&delete, &host, NOW + 13)), Reason::ApprovalNeeded, "{what}");
        let ask = guard.pending(NOW + 13).expect("the person is asked");
        guard.approve(ask.id, Channel::Screen, NOW + 14).expect("the person says yes");
        let step = cleared_for(&mut guard, &delete, &host, NOW + 15);
        guard.delivered(step);
        assert!(guard.decide(&delete, &host, NOW + 16).is_allowed(), "{what}: its own note is gone");
        let stop = with(minimal(Op::Stop), "lease", json!("lease-2"));
        assert!(guard.decide(&stop, &host, NOW + 17).is_allowed());

        // The first is lent again: the word that ended the note of the other was not for this one.
        guard.give(Grant { lease: "lease-3".into(), ttl: MOST_LEASE_MS, ..grant() }, NOW + 18).expect("a new lease is given");
        let first = with(pressing(&["backspace"]), "lease", json!("lease-3"));
        assert!(asks(&mut guard, &first, NOW + 19), "{what}: the first window still has what was selected in it");
    }
}

#[test]
fn a_word_for_a_step_that_another_guard_cleared_is_not_heard() {
    let mut one = with_everything_selected();
    let mut other = with_everything_selected();
    let step = cleared_with_a_yes(&mut one, &pressing(&["backspace"]), NOW + 2);
    other.delivered(step);
    assert!(asks(&mut one, &typing("hello"), NOW + 10), "the guard that cleared it was not told");
    assert!(asks(&mut other, &pressing(&["backspace"]), NOW + 10), "and the other one never noted it");
}

#[test]
fn a_no_to_the_question_after_a_lost_delete_ends_nothing_and_the_question_comes_back() {
    let mut guard = with_everything_selected();
    drop(cleared_with_a_yes(&mut guard, &pressing(&["backspace"]), NOW + 2));
    let text = typing("hello");
    assert!(asks(&mut guard, &text, NOW + 10));
    let ask = guard.pending(NOW + 10).expect("the person is asked");
    guard.dismiss(ask.id, NOW + 11);
    assert_eq!(denied(guard.decide(&text, &facts(), NOW + 12)), Reason::AskRefused, "a no is remembered for a while");
    assert_eq!(denied(guard.decide(&text, &facts(), NOW + 11 + REFUSED_MS)), Reason::ApprovalNeeded, "and then the selection that is still noted asks again");
}

#[test]
fn a_replay_is_held_to_the_same_word_as_an_act() {
    let mut guard = held_long();
    // A replay does not count as work done in the run, so a replayed select-all and a replayed delete can follow each other.
    let select = cleared(&mut guard, &doing(Op::Replay, keys(&["cmd-a"])), NOW + 1);
    guard.delivered(select);
    let delete = doing(Op::Replay, keys(&["backspace"]));
    drop(cleared_with_a_yes(&mut guard, &delete, NOW + 2));
    assert!(asks(&mut guard, &delete, NOW + 10), "the replayed delete was never made");
    let again = cleared_with_a_yes(&mut guard, &delete, NOW + 20);
    guard.delivered(again);
    assert!(guard.decide(&delete, &facts(), NOW + 30).is_allowed());
}
