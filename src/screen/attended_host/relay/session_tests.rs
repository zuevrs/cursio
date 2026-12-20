//! What a Thread's agent missed (a step that the window carried out and whose answer could not be written back) is told to the yes of the person that the step was made under, once, and to no
//! other: not after the person stops and lends the window again, not to the agent that took the Thread over, not to a Thread that is lent the window next, and not by an answer that was only
//! found lost after the yes was over. Nothing is carried out again by any of it. Over stand-ins for how programs came to run, the window's Threads and the platform.

use super::lost_tests::{acts, calls_told, press_in, preview, told, working};
use super::missed::Missed;
use super::*;
use crate::screen::attended;
use crate::screen::attended_host::station::ThreadFacts;
use crate::screen::attended_host::station::tests::{OTHER, Scene, pane_of, window};
use crate::screen::attended_host::tests::{THREAD, initialize};
use crate::screen::attended_ui as ui;
use crate::screen::attended_ui::Controller as _;
use serde_json::json;

/// The yes of the person that `thread` holds now: the id of its lease.
fn lease_of(thread: &str) -> Option<String> {
    attended::live().and_then(|open| open.controller().lease_of(thread))
}

/// What the window says of a Thread of these tests whose agent is `agent`.
fn facts(agent: &str) -> ThreadFacts {
    ThreadFacts { agent: agent.to_string(), initialize: initialize(), a_person_is_at_it: true, pane: pane_of(THREAD) }
}

/// The person says Go for `thread`, in front of them, and the right to work the window: a yes, and a lease of its own.
fn lend(scene: &Scene, thread: &str) {
    scene.go(thread);
    scene.station.request(ui::Request::Work { scope: window() });
    scene.settle();
    assert!(scene.is_open(), "the person's yes opened a share");
}

/// The Thread's agent presses Save, and the program that asked is stopped before it reads the answer: the step was carried out, and the relay was left holding what it came to.
fn cut_off(scene: &Scene, relay: &Relay) {
    let (looked, was_error) = told(&relay.answer(Some(5003), &preview()));
    assert!(!was_error, "{looked}");
    relay.undelivered(relay.answer_for(Some(5003), &press_in(&looked)));
    assert_eq!(acts(scene), 1, "the step was carried out");
    assert_eq!(relay.missed.held(), 1, "and what it came to is kept for the yes that made it");
}

/// An answer to the Thread's program that tells nothing of what was missed and has no picture with it: it is an ordinary answer.
fn assert_told_nothing(answer: &str) {
    let (told, was_error) = told(answer);
    assert!(!was_error, "{told}");
    assert!(told["evidence"]["earlier"].is_null() && calls_told(&told).is_empty(), "{told}");
    let envelope: Value = serde_json::from_str(answer.trim()).expect("an answer is one JSON line");
    assert!(envelope["content"].as_array().is_some_and(|parts| parts.iter().all(|part| part["type"] == "text")), "no picture goes with it: {answer}");
}

#[test]
fn what_a_thread_missed_is_not_told_to_the_yes_that_the_person_gives_after_a_stop() {
    let (scene, relay) = working(&[]);
    let first = lease_of(THREAD);
    cut_off(&scene, &relay);

    scene.press(ui::Intent::Stop);
    assert!(!scene.is_open(), "the stop ended the share");
    lend(&scene, THREAD);
    assert!(first.is_some() && lease_of(THREAD).is_some() && lease_of(THREAD) != first, "the new yes is another lease: {first:?}, {:?}", lease_of(THREAD));

    // A program of the Thread asks. It is the new yes's, and what the step of the old one came to is none of its business: nothing is told, nothing is carried out again, and nothing waits for later.
    assert_told_nothing(&relay.answer(Some(5003), &preview()));
    assert_eq!(acts(&scene), 1, "telling nothing carried nothing out");
    assert_eq!(relay.missed.held(), 0, "what the old yes missed is let go of");
    assert_told_nothing(&relay.answer(Some(5003), &preview()));
}

#[test]
fn a_call_that_finds_the_thread_holding_no_yes_lets_go_of_what_it_missed() {
    let (scene, relay) = working(&[]);
    cut_off(&scene, &relay);
    scene.press(ui::Intent::Stop);

    // The old program asks again before anything is lent: it is turned away, and what it missed is not left waiting for whoever is lent the window next.
    let (turned_away, was_error) = told(&relay.answer(Some(5003), &preview()));
    assert!(was_error && turned_away["evidence"]["earlier"].is_null(), "{turned_away}");
    assert_eq!(relay.missed.held(), 0, "there is no yes that it could be told to");

    lend(&scene, THREAD);
    assert_told_nothing(&relay.answer(Some(5003), &preview()));
    assert_eq!(acts(&scene), 1, "nothing was carried out again");
}

#[test]
fn what_a_thread_missed_is_not_told_after_its_agent_was_replaced_and_nothing_is_told_by_the_answer_that_turns_the_old_one_away() {
    let (scene, relay) = working(&[]);
    cut_off(&scene, &relay);

    // The agent of the Thread is switched. What the person lent was lent to the one that went, and the task is about to end: a program that asks in the meantime is turned away, and the answer
    // that turns it away is no word of the window that the step was made in, so it neither tells what was missed nor spends it.
    scene.station.thread_began(THREAD, facts("codex"));
    let (turned_away, was_error) = told(&relay.answer(Some(5003), &preview()));
    assert!(was_error && turned_away["evidence"]["earlier"].is_null() && !turned_away.to_string().contains("\"calls\""), "{turned_away}");
    assert_eq!(relay.missed.held(), 1, "an answer that served nothing did not spend what was missed");

    scene.settle();
    assert!(!scene.is_open(), "the task ended with the agent that it was for");
    // The Thread holds no yes now, and nothing of what the old agent missed is waiting for the one that takes it over.
    let (closed, was_error) = told(&relay.answer(Some(5003), &preview()));
    assert!(was_error && closed["evidence"]["earlier"].is_null(), "{closed}");
    assert_eq!(relay.missed.held(), 0);
    assert_eq!(acts(&scene), 1, "nothing was carried out again");
}

#[test]
fn what_a_thread_missed_is_not_told_to_the_thread_that_is_lent_the_window_next_nor_to_the_thread_when_it_is_lent_it_again() {
    let (scene, relay) = working(&[OTHER]);
    cut_off(&scene, &relay);

    // The person stops the share and lends the window to the other Thread. Its program is told nothing of the step of the first, which it never made.
    scene.press(ui::Intent::Stop);
    scene.station.select(Some(OTHER));
    lend(&scene, OTHER);
    assert!(lease_of(OTHER).is_some() && lease_of(THREAD).is_none(), "the window is the other Thread's now");
    assert_told_nothing(&relay.answer(Some(6003), &preview()));

    // The first Thread's old program asks and is turned away, and when the window is lent to that Thread again its answers carry nothing of the first yes.
    let (turned_away, was_error) = told(&relay.answer(Some(5003), &preview()));
    assert!(was_error && turned_away["evidence"]["earlier"].is_null(), "{turned_away}");
    scene.press(ui::Intent::Stop);
    scene.station.select(Some(THREAD));
    lend(&scene, THREAD);
    assert_told_nothing(&relay.answer(Some(5003), &preview()));
    assert_eq!(acts(&scene), 1, "nothing was carried out again");
    assert_eq!(relay.missed.held(), 0);
}

#[test]
fn an_answer_that_is_found_lost_after_the_yes_was_replaced_keeps_nothing_for_the_one_after_it() {
    let (scene, relay) = working(&[]);
    let (looked, _) = told(&relay.answer(Some(5003), &preview()));
    // The step is carried out and answered, and the program that asked is gone: it is only found out after the person stopped and lent the window again.
    let lost = relay.answer_for(Some(5003), &press_in(&looked));
    assert_eq!(acts(&scene), 1, "the step was carried out");
    scene.press(ui::Intent::Stop);
    lend(&scene, THREAD);

    relay.undelivered(lost);
    assert_eq!(relay.missed.held(), 0, "the yes that made the step is over, and there is no agent left of it to tell");
    assert_told_nothing(&relay.answer(Some(5003), &preview()));
    assert_eq!(acts(&scene), 1, "nothing was carried out again");
}

#[test]
fn what_an_answer_carried_is_not_kept_for_a_yes_that_came_after_the_answer_was_lost() {
    let (scene, relay) = working(&[]);
    cut_off(&scene, &relay);
    // The next answer carries the note and is lost in its turn, while the person stops and lends the window again: the note was the old yes's, and it goes with it.
    let second = relay.answer_for(Some(5003), &preview());
    assert_eq!(calls_told(&told(&second.text).0).len(), 1, "the yes that missed the step is told of it: {}", second.text);
    scene.press(ui::Intent::Stop);
    lend(&scene, THREAD);

    relay.undelivered(second);
    assert_eq!(relay.missed.held(), 0);
    assert_told_nothing(&relay.answer(Some(5003), &preview()));
}

#[test]
fn what_the_yes_that_made_a_step_missed_is_told_to_it_once_and_a_lost_answer_that_carried_it_keeps_it_for_the_same_yes() {
    let (scene, relay) = working(&[]);
    let own = lease_of(THREAD);
    cut_off(&scene, &relay);

    // The answer that carries it is lost as well, under the same yes: it is not spent, and the answer after it tells it.
    let second = relay.answer_for(Some(5003), &preview());
    assert_eq!(calls_told(&told(&second.text).0).len(), 1, "{}", second.text);
    relay.undelivered(second);
    assert_eq!(relay.missed.held(), 1, "kept for the yes that missed it");
    let (third, was_error) = told(&relay.answer(Some(5003), &preview()));
    assert!(!was_error, "{third}");
    assert_eq!(calls_told(&third).len(), 1, "it is told by the first answer that is written: {third}");
    assert_eq!(lease_of(THREAD), own, "it was one yes throughout");

    // Once: what comes after is as any other answer, and the step was never carried out again.
    assert_told_nothing(&relay.answer(Some(5003), &preview()));
    assert_eq!(relay.missed.held(), 0);
    assert_eq!(acts(&scene), 1);
}

#[test]
fn what_was_kept_under_one_yes_is_told_to_that_yes_alone_and_is_let_go_of_by_any_other() {
    let missed = Missed::default();
    let note = |n: u32| json!({ "n": n });
    missed.put_back("thread-1", "lease-1", vec![note(1)]);
    assert!(missed.take("thread-1", "lease-2").is_empty(), "another yes is told none of it");
    assert!(missed.take("thread-1", "lease-1").is_empty(), "and it is gone for good: the id of a lease is never made again");

    // A Thread has the notes of one yes at a time: a newer yes replaces what an older one left, whichever order they are kept in.
    missed.put_back("thread-1", "lease-1", vec![note(1)]);
    missed.put_back("thread-1", "lease-2", vec![note(2)]);
    assert_eq!(missed.take("thread-1", "lease-2"), [note(2)]);
    missed.put_back("thread-1", "lease-2", vec![note(3)]);
    missed.put_back("thread-1", "lease-2", vec![note(4)]);
    assert_eq!(missed.take("thread-1", "lease-2"), [note(3), note(4)], "under the same yes they add up");

    // What a Thread missed is no other Thread's, whatever the yes, and a Thread that holds no yes lets its notes go.
    missed.put_back("thread-1", "lease-1", vec![note(5)]);
    missed.put_back("thread-2", "lease-1", vec![note(6)]);
    assert!(missed.take("thread-2", "lease-9").is_empty() && missed.take("thread-2", "lease-1").is_empty());
    missed.put_back("thread-2", "lease-1", vec![note(7)]);
    missed.forget("thread-1");
    assert!(missed.take("thread-1", "lease-1").is_empty(), "the Thread held no yes, and nothing is kept for it");
    assert_eq!(missed.take("thread-2", "lease-1"), [note(7)], "another Thread's notes are not touched");
    assert_eq!(missed.held(), 0);
}
