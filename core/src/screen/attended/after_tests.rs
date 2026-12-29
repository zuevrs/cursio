//! A step that was done is followed by a bounded check of the window, and what the agent is told is what the step came to: the window changed, it did not, it is not there
//! any more, or nobody could see. A lease that lapses while the step is under way is told as a step that was sent and not checked, never as one that went well. All of it is
//! the controller over the stand-in window of `rig`, which waits for nothing: no window of the system, no agent and no display.

use super::fake::{Element, Fake};
use super::rig::Rig;
use super::{Authority, Came, Event, Grant};
use serde_json::{Value, json};
use std::sync::Arc;
use std::sync::atomic::{AtomicU32, Ordering};

const THREAD: &str = "thread-1";

fn status(reply: &Value) -> &str {
    reply["evidence"]["result"]["status"].as_str().unwrap_or("none")
}

fn code(reply: &Value) -> &str {
    reply["code"].as_str().unwrap_or("none")
}

/// A window lent to a Thread for ten minutes, where the controller looks after a step, and the agent has looked.
fn lent(fake: Fake) -> (Rig, Grant, Value) {
    let rig = Rig::looking_after(fake);
    let grant = rig.grant_for(THREAD, Authority::Do, 600_000);
    let frame = rig.look(THREAD, &grant)["frame"].clone();
    (rig, grant, frame)
}

/// What the person's hand does to the lease while a request of `op` is under way: `word` is the op that they ask of the controller, and `nth` which of the backend's
/// answers to ops of that word it falls after (the first is 0).
fn hand_after(rig: &Rig, op: &str, nth: u32, word: &'static str, lease: &str) {
    let (controller, seen, lease) = (rig.controller.clone(), Arc::new(AtomicU32::new(0)), lease.to_string());
    rig.fake.after(op, move || {
        if seen.fetch_add(1, Ordering::SeqCst) == nth {
            controller.handle(&Rig::person(), &json!({ "v": 1, "op": word, "lease": lease }));
        }
    });
}

fn the_press_did_not_go_on(rig: &Rig, before: usize) {
    let ops = rig.fake.ops().split_off(before);
    let at = ops.iter().position(|op| op == "act").expect("the press went out");
    assert!(!ops[at..].iter().any(|op| op == "preview"), "nothing is looked at once the lease has lapsed: {ops:?}");
}

/// What a press does in the window of the fake: a line appears in it, as in a window whose button did something.
fn saying_saved_after_a_press(rig: &Rig) {
    let fake = rig.fake.clone();
    rig.fake.after("act", move || fake.add(Element::new("text", "Saved")));
}

#[test]
fn a_step_that_was_done_is_answered_with_the_window_as_it_is_after_it() {
    let (rig, grant, frame) = lent(Fake::new("Fixture"));
    saying_saved_after_a_press(&rig);
    let before = rig.fake.ops().len();
    let done = rig.click(THREAD, &grant, &frame, "Save");
    assert_eq!(done["ok"], true, "{done}");
    assert_eq!(status(&done), "changed", "{done}");
    assert!(done["tree"]["children"].to_string().contains("Saved"), "the tree of the look after the step goes with the answer: {done}");
    assert_ne!(done["frame"], frame, "and it is of the window as it is now");
    assert_eq!(rig.fake.ops().split_off(before), ["preview", "act", "preview", "preview", "preview"], "only reads follow the press while the buttons stay the same");
    let last = rig.fake.seen().pop().expect("the window was asked");
    assert!(["selector", "action", "frame", "image"].iter().all(|key| last.get(*key).is_none()), "the look after names nothing: {last}");
}

#[test]
fn a_window_that_looks_as_it_did_is_unchanged_whether_or_not_the_backend_counts_its_looks() {
    // One fake gives the window another frame at every step, as a backend that numbers its looks does; the other keeps it. What the agent could see is the same in both.
    for fake in [Fake::new("Fixture"), Fake::new("Fixture").with_steady_frames()] {
        let (rig, grant, frame) = lent(fake);
        let done = rig.click(THREAD, &grant, &frame, "Save");
        assert_eq!(done["ok"], true, "{done}");
        assert_eq!(status(&done), "unchanged", "{done}");
        assert_eq!(done["tree"], rig.look(THREAD, &grant)["tree"], "what came with it is the window as a look of its own gives it");
    }
}

#[test]
fn what_the_step_made_appear_in_a_window_that_kept_its_frame_is_a_change_all_the_same() {
    let (rig, grant, frame) = lent(Fake::new("Fixture").with_steady_frames());
    saying_saved_after_a_press(&rig);
    let done = rig.click(THREAD, &grant, &frame, "Save");
    assert_eq!(done["ok"], true, "{done}");
    assert_eq!(status(&done), "changed", "{done}");
    assert!(done["tree"].to_string().contains("Saved"), "{done}");
}

#[test]
fn a_type_is_looked_at_after_as_a_press_is_and_what_was_typed_is_not_told() {
    let (rig, grant, frame) = lent(Fake::new("Fixture"));
    let done = rig.act(THREAD, &grant, &frame, json!({ "role": "textfield", "name": "Name" }), json!({ "kind": "type", "text": "Ada" }));
    assert_eq!(done["ok"], true, "{done}");
    assert_eq!(rig.fake.typed(), [("Name".to_string(), "Ada".to_string())]);
    // A dispatch without field readback cannot establish that the text landed.
    assert_eq!(status(&done), "unverified", "{done}");
    let told = format!("{:?}{}", rig.told(), rig.logged());
    assert!(!told.contains("Ada"), "what was typed is not told: {told}");
}

#[test]
fn a_window_that_closed_by_the_step_is_told_as_gone_and_the_lease_went_with_it() {
    let (rig, grant, frame) = lent(Fake::new("Fixture"));
    let fake = rig.fake.clone();
    rig.fake.after("act", move || fake.close());
    let done = rig.click(THREAD, &grant, &frame, "Save");
    assert_eq!(done["ok"], true, "the step was done: {done}");
    assert_eq!(status(&done), "gone", "{done}");
    assert!(done["tree"].is_null(), "{done}");
    assert!(done["reason"].as_str().is_some_and(|reason| reason.contains("not there any more")), "{done}");
    assert_eq!(code(&rig.look(THREAD, &grant)), "window_gone", "nothing more is looked at under that lease");
}

#[test]
fn a_window_that_is_another_one_after_the_step_is_gone_for_the_lease_that_was_for_the_first() {
    let (rig, grant, frame) = lent(Fake::new("Fixture"));
    let fake = rig.fake.clone();
    rig.fake.after("act", move || fake.recreate());
    let done = rig.click(THREAD, &grant, &frame, "Save");
    assert_eq!(done["ok"], true, "{done}");
    assert_eq!(status(&done), "gone", "{done}");
    assert!(done["tree"].is_null(), "the tree of another window is not given for this one: {done}");
    assert_eq!(code(&rig.look(THREAD, &grant)), "window_gone");
}

#[test]
fn a_press_that_the_person_stopped_while_it_went_out_is_never_told_as_done() {
    let (rig, grant, frame) = lent(Fake::new("Fixture"));
    hand_after(&rig, "act", 0, "stop", &grant.lease);
    let before = rig.fake.ops().len();
    let done = rig.click(THREAD, &grant, &frame, "Save");
    assert_eq!(done["ok"], false, "{done}");
    assert_eq!(code(&done), "revoked", "{done}");
    assert_eq!(done["evidence"]["sent"], true, "it went out, and the agent that is told so does not make it twice: {done}");
    assert!(done["reason"].as_str().is_some_and(|reason| reason.contains("was sent")), "{done}");
    assert!(done["tree"].is_null() && done["evidence"]["result"].is_null(), "{done}");
    assert_eq!(rig.fake.clicks(), ["Save"], "the press did go out");
    the_press_did_not_go_on(&rig, before);
    assert!(!rig.told().iter().any(|event| matches!(event, Event::Worked { .. })), "no word of work that was done: {:?}", rig.told());
}

#[test]
fn a_press_that_the_person_held_while_it_went_out_is_told_as_sent_and_the_lease_stands() {
    let (rig, grant, frame) = lent(Fake::new("Fixture"));
    hand_after(&rig, "act", 0, "pause", &grant.lease);
    let before = rig.fake.ops().len();
    let done = rig.click(THREAD, &grant, &frame, "Save");
    assert_eq!((done["ok"].clone(), code(&done)), (json!(false), "paused"), "{done}");
    assert_eq!(done["evidence"]["sent"], true, "{done}");
    assert_eq!(rig.fake.clicks(), ["Save"]);
    the_press_did_not_go_on(&rig, before);
    // The person lets it go on: the agent looks, as it was told to, and is given the window as it is.
    rig.controller.resume(THREAD).expect("the person lets it go on");
    let again = rig.look(THREAD, &grant);
    assert_eq!(again["ok"], true, "{again}");
}

#[test]
fn a_lease_that_lapses_during_the_look_after_is_told_as_sent_and_not_checked() {
    let (rig, grant, frame) = lent(Fake::new("Fixture"));
    // The first look from here is the one that finds the element for the press; the second is the one after it.
    hand_after(&rig, "preview", 1, "stop", &grant.lease);
    let done = rig.click(THREAD, &grant, &frame, "Save");
    assert_eq!((done["ok"].clone(), code(&done)), (json!(false), "revoked"), "{done}");
    assert_eq!(done["evidence"]["sent"], true, "{done}");
    assert!(done["reason"].as_str().is_some_and(|reason| reason.contains("not checked")), "{done}");
    assert!(done["tree"].is_null() && done["evidence"]["result"].is_null(), "{done}");
    assert_eq!(rig.fake.clicks(), ["Save"]);
    assert!(!rig.told().iter().any(|event| matches!(event, Event::Worked { .. })), "{:?}", rig.told());
}

#[test]
fn a_step_that_did_not_go_is_refused_as_before_and_nothing_is_looked_at_after_it() {
    let (rig, grant, frame) = lent(Fake::new("Fixture"));
    let before = rig.fake.ops().len();
    let failed = rig.act(THREAD, &grant, &frame, json!({ "role": "button", "name": "Save" }), json!({ "kind": "scroll", "lines": 3 }));
    assert_eq!(failed["ok"], false, "{failed}");
    assert!(failed["evidence"]["result"].is_null() && failed["evidence"]["sent"].is_null() && failed["tree"].is_null(), "{failed}");
    assert_eq!(rig.fake.ops().split_off(before), ["preview", "act"], "a step that did not go is not looked at after");
    assert!(!rig.told().iter().any(|event| matches!(event, Event::Worked { .. })), "{:?}", rig.told());
}

#[test]
fn a_step_the_person_said_yes_to_is_answered_with_what_it_came_to_in_the_thread_that_asked() {
    let fake = Fake::new("Fixture").with_element(Element::new("button", "Remove"));
    let rig = Rig::looking_after(fake);
    saying_saved_after_a_press(&rig);
    let grant = rig.grant_for(THREAD, Authority::Do, 600_000);
    rig.needs_approval_for(&["Remove"]);
    let frame = rig.look(THREAD, &grant)["frame"].clone();
    let waiting = rig.click(THREAD, &grant, &frame, "Remove");
    assert_eq!(code(&waiting), "needs_approval", "{waiting}");
    assert!(waiting["evidence"]["result"].is_null(), "nothing was done, so nothing came of it: {waiting}");
    assert!(rig.fake.clicks().is_empty());
    let id = rig.question().expect("the person is asked");
    rig.controller.approve(THREAD, &id).expect("the person's yes is taken");
    let done = rig.click(THREAD, &grant, &frame, "Remove");
    assert_eq!(done["ok"], true, "{done}");
    assert_eq!(status(&done), "changed", "{done}");
    assert_eq!(rig.fake.clicks(), ["Remove"]);
}

fn replay_saved(rig: &Rig, grant: &Grant) -> Value {
    let request = json!({ "v": 1, "op": "replay", "lease": grant.lease, "window": grant.window, "generation": grant.generation });
    rig.ask(&Rig::agent(THREAD), request)
}

#[test]
fn each_replay_step_gets_a_bounded_check_and_the_tree_stays_local() {
    let (rig, grant, frame) = lent(Fake::new("Fixture").with_element(Element::new("button", "Stored")));
    let clicked = rig.click(THREAD, &grant, &frame, "Save");
    assert_ne!(status(&clicked), "none", "{clicked}");
    let frame = rig.look(THREAD, &grant)["frame"].clone();
    assert_eq!(rig.click(THREAD, &grant, &frame, "Stored")["ok"], true);
    rig.fake.recreate();
    assert_eq!(code(&rig.look(THREAD, &grant)), "window_gone");
    let fresh = rig.grant_for(THREAD, Authority::Do, 600_000);
    let fake = rig.fake.clone();
    fake.without("Stored");
    fake.without("Save");
    fake.add(Element::new("button", "Save"));
    rig.fake.after("act", move || {
        if fake.clicks().last().is_some_and(|name| name == "Save") {
            fake.without("Save");
            fake.add(Element::new("button", "Stored"));
        } else {
            fake.without("Stored");
            fake.add(Element::new("button", "Filed"));
        }
    });
    let before = rig.fake.ops().len();
    let replayed = replay_saved(&rig, &fresh);
    assert_eq!(replayed["ok"], true, "{replayed}");
    assert_eq!(rig.fake.ops().split_off(before), ["preview", "preview", "act", "preview", "preview", "preview", "act", "preview"]);
    assert_eq!(status(&replayed), "changed", "{replayed}");
    assert_eq!(replayed["evidence"]["replayed"], 2);
    assert!(replayed["tree"].is_null());
    assert_eq!(came_of(&rig).last(), Some(&Some(Came::Changed)));
}

#[test]
fn a_window_replaced_on_the_last_press_of_a_replay_ends_the_lease() {
    let (rig, grant, frame) = lent(Fake::new("Fixture"));
    assert_eq!(rig.click(THREAD, &grant, &frame, "Save")["ok"], true);
    let fake = rig.fake.clone();
    rig.fake.after("act", move || fake.recreate());
    let replayed = replay_saved(&rig, &grant);
    assert_eq!(status(&replayed), "gone", "{replayed}");
    assert_eq!(came_of(&rig).last(), Some(&Some(Came::Gone)));
    assert!(replayed["tree"].is_null());
    assert_eq!(code(&rig.look(THREAD, &grant)), "window_gone");
    assert_eq!(rig.fake.clicks(), ["Save", "Save"]);
}

#[test]
fn a_stop_while_the_last_replay_press_goes_out_keeps_the_sent_warning() {
    let (rig, grant, frame) = lent(Fake::new("Fixture"));
    assert_eq!(rig.click(THREAD, &grant, &frame, "Save")["ok"], true);
    hand_after(&rig, "act", 0, "stop", &grant.lease);
    let before = rig.fake.ops().len();
    let replayed = replay_saved(&rig, &grant);
    assert_eq!(code(&replayed), "revoked", "{replayed}");
    assert_eq!(replayed["evidence"], json!({ "sent": true, "replayed": 0, "of": 1 }));
    assert_eq!(rig.fake.clicks(), ["Save", "Save"]);
    the_press_did_not_go_on(&rig, before);
}

#[test]
fn the_look_after_a_step_is_not_a_look_of_the_agents_and_is_not_counted_or_announced_as_one() {
    let (rig, grant, frame) = lent(Fake::new("Fixture"));
    let before = rig.controller.stats(THREAD);
    let done = rig.click(THREAD, &grant, &frame, "Save");
    assert_eq!(done["ok"], true, "{done}");
    let after = rig.controller.stats(THREAD);
    assert_eq!(after.requests - before.requests, 1, "one ask of the agent is one request");
    assert_eq!(after.trees, before.trees, "no tree was given to the agent by it: what the adapter reads of it is not given on");
    let looked = rig.told().iter().filter(|event| matches!(event, Event::Looked { .. })).count();
    assert_eq!(looked, 1, "only the look that the agent asked for is told to the person");
}

/// What the person was told that the steps came to, oldest first: the word of the `Worked` event that the strip shows.
fn came_of(rig: &Rig) -> Vec<Option<Came>> {
    rig.told()
        .iter()
        .filter_map(|event| match event {
            Event::Worked { came, .. } => Some(*came),
            _ => None,
        })
        .collect()
}

#[test]
fn the_person_is_told_what_a_step_came_to_by_the_same_word_that_the_agent_gets() {
    let (rig, grant, frame) = lent(Fake::new("Fixture"));
    saying_saved_after_a_press(&rig);
    assert_eq!(status(&rig.click(THREAD, &grant, &frame, "Save")), "changed");
    assert_eq!(came_of(&rig), [Some(Came::Changed)]);
    let (rig, grant, frame) = lent(Fake::new("Fixture"));
    assert_eq!(status(&rig.click(THREAD, &grant, &frame, "Save")), "unchanged");
    assert_eq!(came_of(&rig), [Some(Came::Unchanged)], "a press that did nothing is not told as one that did");
    let (rig, grant, frame) = lent(Fake::new("Fixture"));
    let fake = rig.fake.clone();
    rig.fake.after("act", move || fake.close());
    assert_eq!(status(&rig.click(THREAD, &grant, &frame, "Save")), "gone");
    assert_eq!(came_of(&rig), [Some(Came::Gone)]);
    // Where nothing is looked at after a step, nothing is said of what it came to.
    let rig = Rig::new();
    let grant = rig.grant_for(THREAD, Authority::Do, 600_000);
    let frame = rig.look(THREAD, &grant)["frame"].clone();
    assert_eq!(rig.click(THREAD, &grant, &frame, "Save")["ok"], true);
    assert_eq!(came_of(&rig), [None]);
}

#[test]
fn a_controller_that_is_not_told_to_look_after_a_step_does_not() {
    let rig = Rig::new();
    let grant = rig.grant_for(THREAD, Authority::Do, 600_000);
    let frame = rig.look(THREAD, &grant)["frame"].clone();
    let before = rig.fake.ops().len();
    let done = rig.click(THREAD, &grant, &frame, "Save");
    assert_eq!(done["ok"], true, "{done}");
    assert_eq!(rig.fake.ops().split_off(before), ["preview", "act"]);
    assert!(done["evidence"]["result"].is_null(), "{done}");
}

#[test]
fn a_late_control_update_outlasts_text_churn_without_another_press() {
    let (rig, grant, frame) = lent(Fake::new("Fixture").with_element(Element::new("AXButton", "Expand")));
    let before = rig.fake.ops().len();
    let fake = rig.fake.clone();
    rig.fake.after("act", move || fake.add(Element::new("text", "Busy")));
    let fake = rig.fake.clone();
    let reads = AtomicU32::new(0);
    rig.fake.after("preview", move || {
        // The first preview resolves the selector. The next one has already read the busy state.
        if reads.fetch_add(1, Ordering::SeqCst) == 1 {
            fake.without("Expand");
            fake.add(Element::new("AXButton", "Collapse"));
            fake.change();
        }
    });
    let done = rig.act(THREAD, &grant, &frame, json!({"role":"AXButton","name":"Expand"}), json!({"kind":"click"}));
    assert_eq!(status(&done), "changed", "{done}");
    assert!(done["tree"]["children"].as_array().unwrap().iter().any(|child| child["name"] == "Collapse"));
    assert_eq!(rig.fake.clicks(), ["Expand"]);
    assert_eq!(came_of(&rig), [Some(Came::Changed)]);
    assert_eq!(rig.fake.ops().split_off(before), ["preview", "act", "preview", "preview"]);
}

#[test]
fn disappearance_or_expiry_between_reads_discards_the_earlier_tree() {
    for expire in [false, true] {
        let (rig, grant, frame) = lent(Fake::new("Fixture"));
        let fake = rig.fake.clone();
        let now = rig.now.clone();
        let reads = AtomicU32::new(0);
        rig.fake.after("preview", move || {
            if reads.fetch_add(1, Ordering::SeqCst) == 1 {
                if expire {
                    now.fetch_add(600_000, Ordering::SeqCst);
                } else {
                    fake.recreate();
                }
            }
        });
        let done = rig.click(THREAD, &grant, &frame, "Save");
        assert!(done["tree"].is_null(), "{done}");
        assert_eq!(rig.fake.clicks(), ["Save"]);
        if expire {
            assert_eq!(done["evidence"]["sent"], true);
            assert!(came_of(&rig).is_empty());
        } else {
            assert_eq!(status(&done), "gone");
            assert_eq!(came_of(&rig), [Some(Came::Gone)]);
        }
        let fresh = rig.grant_for("other", Authority::Do, 600_000);
        let next = rig.look("other", &fresh);
        assert_eq!(status(&rig.click("other", &fresh, &next["frame"], "Delete")), "unchanged");
        assert_eq!(rig.fake.clicks(), ["Save", "Delete"]);
    }
}

#[test]
fn a_foreign_read_with_the_same_generation_never_gets_the_owners_window_id() {
    use super::{Adapter, Controller};
    let mut rig = Rig::new();
    let fake = rig.fake.clone();
    let backend = move |request: &Value| {
        let mut reply = fake.handle(request);
        if request["op"] == "preview" && !fake.clicks().is_empty() {
            reply["window"] = "elsewhere".into();
            reply["tree"]["children"][0]["enabled"] = false.into();
        }
        reply
    };
    let controller = Controller::new(Arc::new(backend))
        .with_guard(Arc::new(|_: &Value| json!({"ok":true})))
        .with_ids(|kind| format!("{kind}-local"));
    controller.look_after_steps(std::time::Duration::ZERO);
    rig.controller = Arc::new(controller);
    let grant = rig.grant(THREAD, Authority::Do);
    let frame = rig.look(THREAD, &grant)["frame"].clone();
    let done = rig.click(THREAD, &grant, &frame, "Save");
    assert_eq!(status(&done), "unverified", "{done}");
    assert_eq!(done["evidence"]["result"]["code"], "wrong_window");
    assert!(done["tree"].is_null());
    assert_eq!(rig.fake.clicks(), ["Save"]);
}

#[test]
fn an_omitted_branch_cannot_supply_a_replacement() {
    let fake = Fake::new("Fixture").with_tree(json!({
        "role":"window","children":[{"ref":"e0","role":"button","name":"Save"},{"ref":"group","omitted":1}]
    }));
    let (rig, grant, frame) = lent(fake);
    let done = rig.click(THREAD, &grant, &frame, "Save");
    assert_eq!(status(&done), "unverified", "{done}");
    assert!(done["tree"].is_null());
    assert_eq!(came_of(&rig), [Some(Came::Unseen)]);
    assert_eq!(rig.fake.clicks(), ["Save"]);
}
