//! The person's own yes for a risky action: asked on the screen, for one thing, used once; and what is never put to a yes at all.

use super::rig::Rig;
use super::{APPROVAL_MS, Authority, Code, Event, Grant};
use crate::unpoisoned::Locked as _;
use serde_json::{Value, json};

const THREAD: &str = "thread-1";

/// A window lent to a Thread for ten minutes, where the policy asks the person before anything is done to Delete or Remove, and the agent has looked.
fn risky() -> (Rig, Grant, Value) {
    let fake = super::fake::Fake::new("Fixture").with_element(super::fake::Element::new("button", "Remove"));
    let rig = Rig::over(fake);
    let grant = rig.grant_for(THREAD, Authority::Do, 600_000);
    rig.needs_approval_for(&["Delete", "Remove"]);
    let frame = rig.look(THREAD, &grant)["frame"].clone();
    (rig, grant, frame)
}

fn questions(rig: &Rig) -> usize {
    rig.told().iter().filter(|event| matches!(event, Event::Approval { .. })).count()
}

fn code(reply: &Value) -> &str {
    reply["code"].as_str().unwrap_or("none")
}

#[test]
fn a_risky_action_waits_for_the_person_and_nothing_is_done() {
    let (rig, grant, frame) = risky();
    let reply = rig.click(THREAD, &grant, &frame, "Delete");
    assert_eq!((reply["ok"].clone(), code(&reply)), (json!(false), "needs_approval"), "{reply}");
    assert!(rig.fake.clicks().is_empty(), "the window is not touched");
    let asked = rig.told().into_iter().find_map(|event| match event {
        Event::Approval { thread, target, kind, why, .. } => Some((thread, target.name, kind, why)),
        _ => None,
    });
    let (thread, name, kind, why) = asked.expect("the person is asked");
    assert_eq!((thread.as_str(), name.as_str(), kind), (THREAD, "Delete", "click"));
    assert_eq!(why, "this changes something that is hard to undo", "the words are the policy's");
    assert!(rig.logged().contains("click in Fixture: refused (needs_approval)"), "{}", rig.logged());
}

#[test]
fn the_same_ask_again_is_the_same_question() {
    let (rig, grant, frame) = risky();
    for _ in 0..3 {
        assert_eq!(code(&rig.click(THREAD, &grant, &frame, "Delete")), "needs_approval");
    }
    assert_eq!(questions(&rig), 1, "the person is asked once");
}

#[test]
fn the_persons_yes_lets_that_action_through_once() {
    let (rig, grant, frame) = risky();
    rig.click(THREAD, &grant, &frame, "Delete");
    let id = rig.question().expect("asked");
    rig.controller.approve(THREAD, &id).expect("the person's yes is taken");
    let done = rig.click(THREAD, &grant, &frame, "Delete");
    assert_eq!(done["ok"], true, "{done}");
    assert_eq!(rig.fake.clicks(), ["Delete"]);
    let seen_by_policy = rig.asked.locked().last().cloned().expect("the policy was asked");
    assert_eq!(seen_by_policy["host"]["approval"], json!(id), "the policy is told whose yes it is");
    assert!(rig.logged().contains("click in Fixture: done"), "{}", rig.logged());
    let again = rig.click(THREAD, &grant, &done["frame"], "Delete");
    assert_eq!(code(&again), "needs_approval", "a yes is spent when it is used");
    assert_eq!(rig.fake.clicks(), ["Delete"]);
    assert_eq!(questions(&rig), 2);
}

#[test]
fn a_yes_is_for_one_thing_only() {
    let (rig, grant, frame) = risky();
    rig.click(THREAD, &grant, &frame, "Delete");
    let id = rig.question().expect("asked");
    rig.controller.approve(THREAD, &id).unwrap();
    let other = rig.click(THREAD, &grant, &frame, "Remove");
    assert_eq!(code(&other), "needs_approval", "another element is not what the person said yes to");
    assert!(rig.fake.clicks().is_empty());
    assert_ne!(rig.question(), Some(id), "it is a new question");
    let wanted = rig.click(THREAD, &grant, &frame, "Delete");
    assert_eq!(wanted["ok"], true, "the first yes is still there: {wanted}");
    assert_eq!(rig.fake.clicks(), ["Delete"]);
}

#[test]
fn a_yes_for_one_text_is_not_a_yes_for_another() {
    let (rig, grant, frame) = risky();
    rig.needs_approval_for(&["Name"]);
    let field = || json!({ "role": "textfield", "name": "Name" });
    let say = |text: &str| json!({ "kind": "type", "text": text });
    assert_eq!(code(&rig.act(THREAD, &grant, &frame, field(), say("one"))), "needs_approval");
    let first = rig.question().expect("asked");
    rig.controller.approve(THREAD, &first).unwrap();
    assert_eq!(code(&rig.act(THREAD, &grant, &frame, field(), say("two"))), "needs_approval");
    assert!(rig.fake.typed().is_empty());
    let done = rig.act(THREAD, &grant, &frame, field(), say("one"));
    assert_eq!(done["ok"], true, "{done}");
    assert_eq!(rig.fake.typed(), [("Name".to_string(), "one".to_string())]);
    let told = format!("{:?}{}", rig.told(), rig.logged());
    assert!(!told.contains("one\"") && !told.contains("two\""), "what is typed is not told: {told}");
}

#[test]
fn a_yes_runs_out_and_so_does_a_question() {
    let (rig, grant, frame) = risky();
    rig.click(THREAD, &grant, &frame, "Delete");
    let id = rig.question().expect("asked");
    rig.controller.approve(THREAD, &id).unwrap();
    rig.wait(APPROVAL_MS);
    assert_eq!(code(&rig.click(THREAD, &grant, &frame, "Delete")), "needs_approval", "the yes is old");
    assert!(rig.fake.clicks().is_empty());
    let second = rig.question().expect("asked again");
    rig.wait(APPROVAL_MS);
    let late = rig.controller.approve(THREAD, &second).expect_err("nobody is waiting for it now");
    assert_eq!(late.code, Code::NotFound);
    let withdrawn = rig.told().into_iter().filter(|event| matches!(event, Event::Withdrawn { id, .. } if *id == second)).count();
    assert_eq!(withdrawn, 1, "the screen is told that the question is gone");
}

#[test]
fn only_a_live_question_of_the_thread_can_be_answered() {
    let (rig, grant, frame) = risky();
    assert_eq!(rig.controller.approve(THREAD, "approval-99").expect_err("nothing is asked").code, Code::NotFound);
    rig.click(THREAD, &grant, &frame, "Delete");
    let id = rig.question().expect("asked");
    assert_eq!(rig.controller.approve("thread-2", &id).expect_err("another Thread").code, Code::NoLease);
    assert_eq!(rig.controller.approve(THREAD, "approval-99").expect_err("another question").code, Code::NotFound);
    rig.controller.approve(THREAD, &id).unwrap();
    assert_eq!(rig.controller.approve(THREAD, &id).expect_err("it is answered").code, Code::NotFound);
    // Mended to a deliberate change: a no that comes after a yes that nothing has used yet takes that yes back, once, where it was refused as answered before.
    rig.controller.decline(THREAD, &id).expect("the yes that nothing has used is taken back");
    assert_eq!(rig.controller.decline(THREAD, &id).expect_err("it is answered").code, Code::NotFound);
    assert_eq!(rig.controller.approve(THREAD, &id).expect_err("it is answered").code, Code::NotFound);
}

#[test]
fn an_answer_to_a_screen_that_has_changed_is_not_taken() {
    let (rig, grant, frame) = risky();
    rig.click(THREAD, &grant, &frame, "Delete");
    let id = rig.question().expect("asked");
    rig.fake.change();
    let now = rig.look(THREAD, &grant)["frame"].clone();
    assert_ne!(now, frame);
    let late = rig.controller.approve(THREAD, &id).expect_err("the person looked at another screen");
    // Mended to the new fact: the look that saw the other screen took the question back, so the late yes finds nobody waiting (`NotFound`); it used to find the question and be
    // refused as `Stale`. Nothing is said yes to either way.
    assert_eq!(late.code, Code::NotFound);
    assert!(rig.told().iter().any(|event| matches!(event, Event::Withdrawn { id: gone, .. } if *gone == id)));
    assert_eq!(code(&rig.click(THREAD, &grant, &now, "Delete")), "needs_approval", "nothing was said yes to");
    assert!(rig.fake.clicks().is_empty());
}

#[test]
fn a_question_is_taken_back_when_the_agent_sees_another_screen_and_not_when_it_sees_the_same_one() {
    let (rig, grant, frame) = risky();
    let taken_back = |id: &str| rig.told().iter().filter(|event| matches!(event, Event::Withdrawn { id: gone, .. } if gone.as_str() == id)).count();
    rig.click(THREAD, &grant, &frame, "Delete");
    let id = rig.question().expect("asked");
    assert_eq!(rig.look(THREAD, &grant)["frame"], frame, "the screen is as it was");
    assert_eq!(taken_back(&id), 0, "a look of the same screen leaves the question where it is");

    rig.fake.change();
    let now = rig.look(THREAD, &grant)["frame"].clone();
    assert_ne!(now, frame);
    assert_eq!(taken_back(&id), 1, "the screen that the person was asked about is gone");
    rig.look(THREAD, &grant);
    assert_eq!(taken_back(&id), 1, "and it is said once");

    // The agent that still means it asks of the screen that is there, and the person is asked again, a new question that a yes can be given to.
    assert_eq!(code(&rig.click(THREAD, &grant, &now, "Delete")), "needs_approval");
    let again = rig.question().expect("asked again");
    assert_ne!(again, id);
    rig.controller.approve(THREAD, &again).expect("the yes to the question of this screen is taken");
    assert_eq!(rig.click(THREAD, &grant, &now, "Delete")["ok"], true);
    assert_eq!(rig.fake.clicks(), ["Delete"], "one press, for the one yes");
}

#[test]
fn the_persons_no_stands_while_the_screen_is_as_it_was() {
    let (rig, grant, frame) = risky();
    rig.click(THREAD, &grant, &frame, "Delete");
    let id = rig.question().expect("asked");
    rig.controller.decline(THREAD, &id).unwrap();
    for _ in 0..2 {
        let again = rig.click(THREAD, &grant, &frame, "Delete");
        assert_eq!(code(&again), "denied", "{again}");
    }
    assert_eq!(questions(&rig), 1, "the person is not asked again");
    assert!(rig.told().iter().any(|event| matches!(event, Event::Declined { id: said, .. } if *said == id)));
    rig.fake.change();
    let now = rig.look(THREAD, &grant)["frame"].clone();
    assert_eq!(code(&rig.click(THREAD, &grant, &now, "Delete")), "needs_approval", "another screen is another question");
    assert_eq!(questions(&rig), 2);
}

#[test]
fn what_the_person_said_is_void_when_the_lease_is_held_or_ends() {
    let (rig, grant, frame) = risky();
    rig.click(THREAD, &grant, &frame, "Delete");
    let asked = rig.question().expect("asked");
    rig.ask(&Rig::person(), json!({ "v": 1, "op": "pause" }));
    assert!(rig.told().iter().any(|event| matches!(event, Event::Withdrawn { id, .. } if *id == asked)), "the question is taken back");
    assert_eq!(rig.controller.approve(THREAD, &asked).expect_err("nobody is waiting").code, Code::NotFound);

    // A yes that was given, then a hand on the mouse: the agent that goes on must be told yes again.
    rig.controller.resume(THREAD).unwrap();
    let frame = rig.look(THREAD, &grant)["frame"].clone();
    rig.click(THREAD, &grant, &frame, "Delete");
    let id = rig.question().expect("asked");
    rig.controller.approve(THREAD, &id).unwrap();
    rig.ask(&Rig::person(), json!({ "v": 1, "op": "pause" }));
    rig.controller.resume(THREAD).unwrap();
    let frame = rig.look(THREAD, &grant)["frame"].clone();
    assert_eq!(code(&rig.click(THREAD, &grant, &frame, "Delete")), "needs_approval", "the yes did not survive the pause");
    assert!(rig.fake.clicks().is_empty());

    // A yes that was given, then the lease ended: a new lease has no yes.
    let id = rig.question().expect("asked");
    rig.controller.approve(THREAD, &id).unwrap();
    rig.ask(&Rig::person(), json!({ "v": 1, "op": "stop" }));
    let grant = rig.grant_for(THREAD, Authority::Do, 600_000);
    let frame = rig.look(THREAD, &grant)["frame"].clone();
    assert_eq!(code(&rig.click(THREAD, &grant, &frame, "Delete")), "needs_approval", "the old lease's yes is gone");
    assert!(rig.fake.clicks().is_empty());
}

#[test]
fn a_new_question_takes_the_place_of_the_one_before() {
    let (rig, grant, frame) = risky();
    rig.click(THREAD, &grant, &frame, "Delete");
    let first = rig.question().expect("asked");
    rig.click(THREAD, &grant, &frame, "Remove");
    let second = rig.question().expect("asked");
    assert_ne!(first, second);
    assert!(rig.told().iter().any(|event| matches!(event, Event::Withdrawn { id, .. } if *id == first)));
    assert_eq!(rig.controller.approve(THREAD, &first).expect_err("it was taken back").code, Code::NotFound);
    rig.controller.approve(THREAD, &second).unwrap();
}

#[test]
fn an_agent_cannot_answer_for_the_person() {
    let (rig, grant, frame) = risky();
    rig.click(THREAD, &grant, &frame, "Delete");
    let id = rig.question().expect("asked");
    let agent = Rig::agent(THREAD);
    let with_key = json!({
        "v": 1, "op": "act", "lease": grant.lease, "window": grant.window, "generation": grant.generation, "frame": frame,
        "selector": { "role": "button", "name": "Delete" }, "action": { "kind": "click" }, "approval": id,
    });
    assert_eq!(code(&rig.ask(&agent, with_key)), "bad_request", "no key of the agent carries a yes");
    for op in ["approve", "yes", "allow"] {
        assert_eq!(code(&rig.ask(&agent, json!({ "v": 1, "op": op, "approval": id }))), "bad_request", "{op}");
    }
    assert!(rig.fake.clicks().is_empty());
}

#[test]
fn a_policy_that_asks_again_after_a_yes_is_not_asked_to_ask_the_person_twice() {
    let (rig, grant, frame) = risky();
    *rig.policy.locked() = Some(std::sync::Arc::new(|_: &Value| super::Response::no(Code::NeedsApproval, "always")));
    rig.click(THREAD, &grant, &frame, "Delete");
    let id = rig.question().expect("asked");
    rig.controller.approve(THREAD, &id).unwrap();
    let again = rig.click(THREAD, &grant, &frame, "Delete");
    assert_eq!(code(&again), "needs_approval");
    assert!(rig.fake.clicks().is_empty());
    assert_eq!(questions(&rig), 1, "the yes is spent, and no new question is made out of a policy that does not take it");
}

#[test]
fn a_password_is_never_put_to_a_yes_and_never_typed_by_an_agent() {
    let (rig, grant, frame) = risky();
    rig.needs_approval_for(&["Password"]);
    let field = json!({ "role": "textfield", "name": "Password" });
    let reply = rig.act(THREAD, &grant, &frame, field.clone(), json!({ "kind": "type", "text": "not-a-real-secret" }));
    assert_eq!(code(&reply), "protected", "{reply}");
    assert_eq!(questions(&rig), 0, "the person is not asked: it is theirs to type");
    let keyed = rig.act(THREAD, &grant, &frame, field.clone(), json!({ "kind": "key", "keys": ["return"] }));
    assert_eq!(code(&keyed), "protected", "{keyed}");
    assert!(rig.fake.typed().is_empty());
    assert!(!rig.asked.locked().iter().any(|request| request["op"] == "act"), "the policy was not even asked");
    assert!(!format!("{:?}{}", rig.told(), rig.logged()).contains("not-a-real-secret"));
    // To click it, so that the person can type, is not typing: the policy is the one to say.
    *rig.policy.locked() = None;
    let click = rig.act(THREAD, &grant, &frame, field, json!({ "kind": "click" }));
    assert_eq!(click["ok"], true, "{click}");
}

#[test]
fn a_field_that_the_backend_does_not_vouch_for_is_typed_by_the_person() {
    let rig = Rig::over(super::fake::Fake::new("Fixture").with_silent_facts());
    let grant = rig.grant("thread-1", Authority::Do);
    let frame = rig.look(THREAD, &grant)["frame"].clone();
    let name = json!({ "role": "textfield", "name": "Name" });
    let typed = rig.act(THREAD, &grant, &frame, name, json!({ "kind": "type", "text": "hello" }));
    assert_eq!(code(&typed), "protected", "{typed}");
    assert!(rig.fake.typed().is_empty());
    let clicked = rig.click(THREAD, &grant, &frame, "Save");
    assert_eq!(clicked["ok"], true, "a click needs no word about secrets: {clicked}");
}

#[test]
fn a_change_in_protection_requires_a_new_answer_even_on_the_same_frame() {
    use super::fake::Element;

    let (rig, grant, frame) = risky();
    let click = || rig.click(THREAD, &grant, &frame, "Delete");
    assert_eq!(code(&click()), "needs_approval");
    let first = rig.question().unwrap();
    rig.controller.approve(THREAD, &first).unwrap();
    rig.fake.without("Delete");
    rig.fake.add(Element::new("button", "Delete").secure());
    assert_eq!(code(&click()), "needs_approval");
    assert_ne!(rig.question().unwrap(), first);
    assert!(rig.fake.clicks().is_empty());
}
