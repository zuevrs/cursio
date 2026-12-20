//! A step that the window carried out and whose answer could not be written back (the program that asked was stopped, or did not wait) is not lost to the agent: the next answer
//! to its Thread says what the step came to, once, and never to another Thread. Over stand-ins for how programs came to run, the window's Threads and the platform.

use super::missed::{Missed, carry};
use super::*;
use crate::screen::attended_host::station::tests::{OTHER, Scene, scene, window};
use crate::screen::attended_host::tests::{THREAD, said};
use crate::screen::attended_ui as ui;
use crate::screen::attended_ui::Controller as _;
use crate::unpoisoned::Locked as _;
use serde_json::json;
use std::collections::HashMap;

/// How programs came to run: a table of each program and the one that started it.
struct Tree(HashMap<u32, u32>);

impl Kin for Tree {
    fn parent(&self, pid: u32) -> Option<u32> {
        self.0.get(&pid).copied()
    }
}

/// The program of each pane, as the session says it.
fn shells(pane: u32) -> Option<u32> {
    match pane {
        11 => Some(4001),
        12 => Some(4002),
        _ => None,
    }
}

/// A tool's program (5003) was started by an agent (5002) that the program of a Thread (5001) started under the shell of pane 11 (4001); the same under pane 12 is 6003.
fn relay_of(scene: &Scene) -> Arc<Relay> {
    let tree = Tree(HashMap::from([(5003, 5002), (5002, 5001), (5001, 4001), (4001, 1), (6003, 6002), (6002, 6001), (6001, 4002), (4002, 1)]));
    Relay::new(scene.station.clone(), Arc::new(tree), Arc::new(Panes::new(scene.station.clone(), Arc::new(shells))))
}

/// The Threads of `others` are open beside the one that the person gave the window and the right to work it, and the relay its agent's tool speaks to.
pub(super) fn working(others: &[&str]) -> (Scene, Arc<Relay>) {
    let scene = scene();
    scene.thread(THREAD);
    for other in others {
        scene.thread(other);
    }
    scene.station.select(Some(THREAD));
    scene.go(THREAD);
    scene.station.request(ui::Request::Work { scope: window() });
    scene.settle();
    let relay = relay_of(&scene);
    (scene, relay)
}

pub(super) fn preview() -> String {
    json!({ "op": "preview" }).to_string()
}

pub(super) fn told(answer: &str) -> (Value, bool) {
    said(&serde_json::from_str(answer).expect("an answer is one JSON line"))
}

/// The call that presses Save in the tree that `looked` is the answer with.
pub(super) fn press_in(looked: &Value) -> String {
    let save = looked["tree"]["root"]["children"].as_array().and_then(|nodes| nodes.iter().find(|node| node["name"] == "Save")).expect("Save is in the tree").clone();
    json!({ "op": "act", "frame": looked["tree"]["frame"].clone(), "selector": { "id": save["id"] }, "action": { "kind": "press" } }).to_string()
}

pub(super) fn acts(scene: &Scene) -> usize {
    scene.machine.asked.locked().iter().filter(|request| request["op"] == "act").count()
}

pub(super) fn calls_told(answer: &Value) -> Vec<Value> {
    answer["evidence"]["earlier"]["calls"].as_array().cloned().unwrap_or_default()
}

#[test]
fn a_step_whose_answer_was_never_written_back_is_told_by_the_next_answer_of_its_thread() {
    let (scene, relay) = working(&[]);
    let (looked, was_error) = told(&relay.answer(Some(5003), &preview()));
    assert!(!was_error, "{looked}");
    let press = press_in(&looked);
    // The program that asked is stopped while the window carries the step out: the answer is made, and there is nobody to write it to.
    let lost = relay.answer_for(Some(5003), &press);
    assert_eq!(acts(&scene), 1, "the step was carried out");
    relay.undelivered(lost);

    // The agent looks, as it must, and is told what became of the step it did not get an answer to.
    let (again, was_error) = told(&relay.answer(Some(5003), &preview()));
    assert!(!was_error, "{again}");
    let earlier = calls_told(&again);
    assert_eq!(earlier.len(), 1, "{again}");
    assert_eq!((earlier[0]["call"]["op"].clone(), earlier[0]["call"]["action"].clone(), earlier[0]["ok"].clone()), (json!("act"), json!("press"), json!(true)), "{again}");
    assert!(again["evidence"]["earlier"]["note"].as_str().is_some_and(|note| note.contains("Do not make them again")), "{again}");
    assert_eq!(acts(&scene), 1, "telling it carried nothing out again");

    // Once: what comes after is as any other answer.
    let (third, _) = told(&relay.answer(Some(5003), &preview()));
    assert!(third["evidence"]["earlier"].is_null(), "{third}");
}

#[test]
fn a_step_that_was_written_back_is_told_to_nobody_again() {
    let (_scene, relay) = working(&[]);
    let (looked, _) = told(&relay.answer(Some(5003), &preview()));
    let (acted, was_error) = told(&relay.answer(Some(5003), &press_in(&looked)));
    assert!(!was_error, "{acted}");
    let (next, _) = told(&relay.answer(Some(5003), &preview()));
    assert!(next["evidence"]["earlier"].is_null(), "{next}");
}

#[test]
fn what_an_answer_carried_and_could_not_be_written_is_kept_for_the_one_after_it() {
    let (_scene, relay) = working(&[]);
    let (looked, _) = told(&relay.answer(Some(5003), &preview()));
    relay.undelivered(relay.answer_for(Some(5003), &press_in(&looked)));
    // The answer that carries it is lost as well: it is not spent.
    let second = relay.answer_for(Some(5003), &preview());
    assert_eq!(calls_told(&told(&second.text).0).len(), 1, "{}", second.text);
    relay.undelivered(second);
    let (third, _) = told(&relay.answer(Some(5003), &preview()));
    assert_eq!(calls_told(&third).len(), 1, "{third}");
}

#[test]
fn a_look_or_a_call_that_no_thread_made_that_was_not_written_back_is_nothing_to_tell() {
    let (_scene, relay) = working(&[]);
    relay.undelivered(relay.answer_for(Some(5003), &preview()));
    // No pane started this program: its call is refused, and a refusal that went nowhere is no step.
    relay.undelivered(relay.answer_for(Some(7001), &preview()));
    relay.undelivered(relay.answer_for(None, &act_call().to_string()));
    let (next, _) = told(&relay.answer(Some(5003), &preview()));
    assert!(next["evidence"]["earlier"].is_null(), "{next}");
}

#[test]
fn what_one_thread_missed_is_not_told_to_another_nor_spent_by_it() {
    let (_scene, relay) = working(&[OTHER]);
    let (looked, _) = told(&relay.answer(Some(5003), &preview()));
    relay.undelivered(relay.answer_for(Some(5003), &press_in(&looked)));
    // The program of the other Thread asks: it holds no task, and it is told nothing of the step of this one.
    let (other, was_error) = told(&relay.answer(Some(6003), &preview()));
    assert!(was_error && other["evidence"]["earlier"].is_null() && !other.to_string().contains("\"calls\""), "{other}");
    let (mine, _) = told(&relay.answer(Some(5003), &preview()));
    assert_eq!(calls_told(&mine).len(), 1, "the Thread's own step was waiting for it all the same: {mine}");
}

#[test]
fn a_question_whether_a_window_is_lent_and_a_call_that_says_a_word_of_the_hosts_take_nothing_that_was_kept_for_the_agents_next_call() {
    use crate::screen::attended_agent::mcp::{PROBE, says_lent};
    let (_scene, relay) = working(&[]);
    let (looked, _) = told(&relay.answer(Some(5003), &preview()));
    relay.undelivered(relay.answer_for(Some(5003), &press_in(&looked)));
    // A server of tools asks before it lists its tool and around each call, and the answer is a refusal that no agent reads.
    for _ in 0..3 {
        let answer = relay.answer(Some(5003), PROBE);
        assert!(says_lent(&answer), "{answer}");
        assert!(told(&answer).0["evidence"]["earlier"].is_null(), "{answer}");
    }
    let (refused, was_error) = told(&relay.answer(Some(5003), &json!({ "op": "preview", "lease": "mine" }).to_string()));
    assert!(was_error && refused["evidence"]["earlier"].is_null(), "{refused}");
    let (next, _) = told(&relay.answer(Some(5003), &preview()));
    assert_eq!(calls_told(&next).len(), 1, "the agent's own next call is the one that is told: {next}");
}

fn act_call() -> Value {
    json!({ "op": "act", "frame": "f1", "selector": { "id": "b1", "role": "button", "name": "Save" }, "action": { "kind": "press" } })
}

/// The tool's answer as the program that speaks it gives it: one text, which is the answer of the boundary.
fn envelope(answer: &Value) -> Value {
    json!({ "content": [{ "type": "text", "text": answer.to_string() }], "isError": answer["ok"] != true })
}

/// The yes of the person that these notes were made under: the id of a lease. A note is kept under one and told under it alone (`session_tests`).
const GRANT: &str = "lease-1";

// The five tests below are mended to the new fact that what a Thread missed is kept under the yes of the person that the step was made under: `keep`, `put_back` and `take` say it, and
// what they assert of the notes is as it was.
#[test]
fn a_step_that_went_out_is_kept_in_the_agents_own_words_with_what_it_came_to() {
    let missed = Missed::default();
    let answer = json!({ "ok": true, "reason": "done", "evidence": { "result": { "status": "changed" } } });
    missed.keep("thread-1", GRANT, &act_call(), &envelope(&answer));
    let kept = missed.take("thread-1", GRANT);
    assert_eq!(kept.len(), 1);
    assert_eq!(kept[0]["call"], json!({ "op": "act", "action": "press", "element": { "id": "b1", "role": "button", "name": "Save" } }));
    assert_eq!((kept[0]["ok"].clone(), kept[0]["reason"].clone(), kept[0]["result"]["status"].clone()), (json!(true), json!("done"), json!("changed")));
    assert!(missed.take("thread-1", GRANT).is_empty(), "it is told once");
    assert!(missed.take("thread-2", GRANT).is_empty(), "it is that Thread's alone");
}

#[test]
fn a_step_that_was_sent_and_not_checked_is_kept_too_with_the_code_of_what_lapsed() {
    let missed = Missed::default();
    let answer = json!({ "ok": false, "reason": "the lease ended while this was being done", "evidence": { "sent": true, "code": "revoked" } });
    missed.keep("thread-1", GRANT, &act_call(), &envelope(&answer));
    let kept = missed.take("thread-1", GRANT);
    assert_eq!(kept.len(), 1);
    assert_eq!((kept[0]["ok"].clone(), kept[0]["code"].clone()), (json!(false), json!("revoked")));
}

#[test]
fn what_was_no_step_that_went_out_is_not_kept() {
    let missed = Missed::default();
    let refused = json!({ "ok": false, "reason": "the person said no", "evidence": { "code": "denied" } });
    let done = json!({ "ok": true, "reason": "done" });
    missed.keep("thread-1", GRANT, &act_call(), &envelope(&refused));
    missed.keep("thread-1", GRANT, &json!({ "op": "preview" }), &envelope(&done));
    missed.keep("thread-1", GRANT, &json!({ "op": "show", "frame": "f1", "selector": { "id": "b1" } }), &envelope(&done));
    missed.keep("thread-1", GRANT, &act_call(), &json!({ "content": [{ "type": "text", "text": "not json" }] }));
    missed.keep("thread-1", GRANT, &act_call(), &json!("not an envelope"));
    assert!(missed.take("thread-1", GRANT).is_empty());
}

#[test]
fn what_a_step_typed_is_not_in_what_is_kept_of_it_and_the_agents_words_are_cut() {
    let missed = Missed::default();
    let call = json!({
        "op": "act", "frame": "f1",
        "selector": { "id": "f1", "role": "textfield", "name": "n".repeat(500) },
        "action": { "kind": "set_value", "value": "hunter2 is the password" },
    });
    missed.keep("thread-1", GRANT, &call, &envelope(&json!({ "ok": true, "reason": "done" })));
    let kept = missed.take("thread-1", GRANT);
    assert_eq!(kept.len(), 1);
    assert!(!kept[0].to_string().contains("hunter2"), "{}", kept[0]);
    assert!(kept[0]["call"]["element"]["name"].as_str().is_some_and(|name| name.chars().count() <= 80), "{}", kept[0]);
}

#[test]
fn a_thread_keeps_the_newest_few_and_only_a_few_threads_are_kept() {
    let missed = Missed::default();
    for n in 0..8 {
        missed.put_back("thread-1", GRANT, vec![json!({ "n": n })]);
    }
    let kept = missed.take("thread-1", GRANT);
    assert_eq!(kept.iter().map(|note| note["n"].clone()).collect::<Vec<_>>(), [json!(3), json!(4), json!(5), json!(6), json!(7)], "the newest five, oldest first");
    for n in 0..20 {
        missed.put_back(&format!("thread-{n}"), GRANT, vec![json!({ "n": n })]);
    }
    let held = (0..20).filter(|n| !missed.take(&format!("thread-{n}"), GRANT).is_empty()).count();
    assert_eq!(held, 16, "the Threads that went and never called again are let go of, oldest first");
}

#[test]
fn notes_are_carried_in_the_evidence_of_the_answer_and_an_answer_that_cannot_take_them_is_left_as_it_was() {
    let note = json!({ "call": { "op": "act", "action": "press" }, "ok": true });
    let mut look = envelope(&json!({ "ok": true, "reason": "seen", "tree": { "frame": "f2" } }));
    assert!(carry(&mut look, std::slice::from_ref(&note)));
    let inner: Value = serde_json::from_str(look["content"][0]["text"].as_str().expect("text")).expect("still one JSON text");
    assert_eq!(inner["evidence"]["earlier"]["calls"], json!([note]));
    assert_eq!(inner["tree"]["frame"], "f2", "the rest of the answer is as it was");

    let mut with_evidence = envelope(&json!({ "ok": false, "reason": "no", "evidence": { "code": "stale" } }));
    assert!(carry(&mut with_evidence, std::slice::from_ref(&note)));
    let inner: Value = serde_json::from_str(with_evidence["content"][0]["text"].as_str().expect("text")).expect("JSON");
    assert_eq!((inner["evidence"]["code"].clone(), inner["evidence"]["earlier"]["calls"].clone()), (json!("stale"), json!([note])));

    for mut not_theirs in [json!({ "something": "else" }), json!({ "content": [{ "text": "not json" }] }), envelope(&json!({ "ok": true, "evidence": "words" })), envelope(&json!(["a list"]))] {
        let before = not_theirs.clone();
        assert!(!carry(&mut not_theirs, std::slice::from_ref(&note)), "{before}");
        assert_eq!(not_theirs, before, "an answer that cannot take them is left as it was");
    }
}
