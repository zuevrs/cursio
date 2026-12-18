//! A yes is for the element that the person was shown, by what it is, what it is called and where it stands, and for the thing that the policy said it does: not only for
//! the place that the agent pointed at, which a window that lays its elements out again fills with another one.

use super::approval::{fingerprint, is_told_apart};
use super::fake::{Element, Fake};
use super::rig::Rig;
use super::{Action, Authority, Code, Event, Grant, Op, Rect, Request, Response, Selector, Target};
use crate::unpoisoned::Locked as _;
use serde_json::{Value, json};
use std::sync::{Arc, Mutex};

const THREAD: &str = "thread-1";

fn request(reference: &str) -> Request {
    Request {
        selector: Some(Selector { reference: Some(reference.to_string()), ..Selector::default() }),
        action: Some(Action::Click),
        ..Request::of(Op::Act)
    }
}

fn element(role: &str, name: &str) -> Target {
    Target { role: role.to_string(), name: name.to_string(), secure: false, rect: None }
}

/// A window of Delete, Name, Password and Send, lent for ten minutes, where the policy asks before anything is done to Delete or Send, and the agent has looked.
fn laid_out() -> (Rig, Grant, Value) {
    let fake = Fake::new("Fixture").with_element(Element::new("button", "Send"));
    fake.without("Save");
    let rig = Rig::over(fake);
    let grant = rig.grant_for(THREAD, Authority::Do, 600_000);
    rig.needs_approval_for(&["Delete", "Send"]);
    let frame = rig.look(THREAD, &grant)["frame"].clone();
    (rig, grant, frame)
}

/// A click on the element that a reference of the frame points at.
fn click_ref(rig: &Rig, grant: &Grant, frame: &Value, reference: &str) -> Value {
    rig.act(THREAD, grant, frame, json!({ "ref": reference }), json!({ "kind": "click" }))
}

fn code(reply: &Value) -> &str {
    reply["code"].as_str().unwrap_or("none")
}

/// The name of the element that the person was asked about last.
fn asked_about(rig: &Rig) -> Option<String> {
    rig.told().into_iter().rev().find_map(|event| match event {
        Event::Approval { target, .. } => Some(target.name),
        _ => None,
    })
}

fn questions(rig: &Rig) -> usize {
    rig.told().iter().filter(|event| matches!(event, Event::Approval { .. })).count()
}

#[test]
fn what_a_yes_is_kept_for_tells_what_the_element_is_and_not_only_where_it_was_pointed_at() {
    let said = "this deletes something";
    let delete = fingerprint(&request("e0"), &element("button", "Delete"), said);
    assert_eq!(delete, fingerprint(&request("e0"), &element("button", "Delete"), said));
    assert_ne!(delete, fingerprint(&request("e0"), &element("button", "Send"), said), "another name");
    assert_ne!(delete, fingerprint(&request("e0"), &element("textfield", "Delete"), said), "another kind");
    assert_ne!(delete, fingerprint(&request("e1"), &element("button", "Delete"), said), "another pointing");
    assert_ne!(delete, fingerprint(&request("e0"), &element("button", "Delete"), "this sends something"), "another thing that it does");
    // Two elements never come out as one string, whatever their words hold.
    assert_ne!(fingerprint(&request("e0"), &element("a\nb", "c"), said), fingerprint(&request("e0"), &element("a", "b\nc"), said));
    assert_ne!(fingerprint(&request("e0"), &element("ab", "c"), said), fingerprint(&request("e0"), &element("a", "bc"), said));
    assert_ne!(fingerprint(&request("e0"), &element("a", ""), said), fingerprint(&request("e0"), &element("", "a"), said));
    assert_ne!(fingerprint(&request("e0"), &element("a", ""), "b\nc"), fingerprint(&request("e0"), &element("a", "b"), "c"));
}

/// A deliberate change of what this pinned: where the element is drawn is part of what it is told by, since two elements of one kind and one name differ by nothing else.
#[test]
fn where_the_element_stands_is_part_of_what_a_yes_is_kept_for() {
    let said = "this deletes something";
    let at = |x: f64, y: f64| Target { rect: Some(Rect { x, y, w: 80.0, h: 24.0 }), ..element("button", "Delete") };
    let here = fingerprint(&request("e0"), &at(10.0, 20.0), said);
    assert_eq!(here, fingerprint(&request("e0"), &at(10.0, 20.0), said));
    assert_ne!(here, fingerprint(&request("e0"), &at(10.0, 60.0), said), "another place");
    assert_ne!(here, fingerprint(&request("e0"), &at(11.0, 20.0), said), "a point away is another place");
    assert_eq!(here, fingerprint(&request("e0"), &at(10.4, 19.6), said), "a hair apart on two looks is the same place");
    assert_ne!(here, fingerprint(&request("e0"), &Target { rect: Some(Rect { x: 10.0, y: 20.0, w: 80.0, h: 48.0 }), ..element("button", "Delete") }, said), "another size");
    // A place that was told is not one that was not: only what can be told to differ is told apart.
    assert_ne!(here, fingerprint(&request("e0"), &element("button", "Delete"), said));
}

#[test]
fn an_element_is_told_apart_when_it_has_a_kind_or_a_name() {
    assert!(is_told_apart(&element("button", "Delete")));
    assert!(is_told_apart(&element("textfield", "")));
    assert!(is_told_apart(&element("", "Delete")));
    assert!(!is_told_apart(&element("", "")), "an element that was not told at all is not one that a yes can be for");
}

#[test]
fn a_yes_to_delete_is_not_spent_on_send_when_a_new_layout_puts_send_where_delete_was() {
    let (rig, grant, frame) = laid_out();
    assert_eq!(code(&click_ref(&rig, &grant, &frame, "e0")), "needs_approval");
    assert_eq!(asked_about(&rig).as_deref(), Some("Delete"));
    let delete = rig.question().expect("asked about Delete");
    rig.controller.approve(THREAD, &delete).expect("the person's yes is taken");

    // The same frame and the same reference, and the tree was laid out again: e0 is Send.
    rig.fake.reverse();
    let again = click_ref(&rig, &grant, &frame, "e0");
    assert_eq!(code(&again), "needs_approval", "{again}");
    assert!(rig.fake.clicks().is_empty(), "the window is not touched: {:?}", rig.fake.clicks());
    let seen_by_policy = rig.asked.locked().last().cloned().expect("the policy was asked");
    assert!(seen_by_policy["host"]["approval"].is_null(), "the yes was not given to the policy for another element: {seen_by_policy}");
    assert_eq!(asked_about(&rig).as_deref(), Some("Send"), "the person is asked about what is there now");
    assert_eq!(questions(&rig), 2);

    // Their yes to Send is for Send, once.
    let send = rig.question().expect("asked about Send");
    assert_ne!(send, delete);
    rig.controller.approve(THREAD, &send).expect("the person's yes is taken");
    let done = click_ref(&rig, &grant, &frame, "e0");
    assert_eq!(done["ok"], true, "{done}");
    assert_eq!(rig.fake.clicks(), ["Send"]);
    assert_eq!(code(&click_ref(&rig, &grant, &done["frame"], "e0")), "needs_approval", "that yes is spent");
    assert_eq!(rig.fake.clicks(), ["Send"]);
}

#[test]
fn the_yes_to_delete_is_kept_for_delete_when_the_layout_comes_back() {
    let (rig, grant, frame) = laid_out();
    click_ref(&rig, &grant, &frame, "e0");
    let delete = rig.question().expect("asked about Delete");
    rig.controller.approve(THREAD, &delete).expect("the person's yes is taken");

    rig.fake.reverse();
    assert_eq!(code(&click_ref(&rig, &grant, &frame, "e0")), "needs_approval");
    rig.fake.reverse();
    let done = click_ref(&rig, &grant, &frame, "e0");
    assert_eq!(done["ok"], true, "the person's yes to Delete is for Delete, wherever it stands: {done}");
    assert_eq!(rig.fake.clicks(), ["Delete"]);
}

#[test]
fn stop_takes_the_yes_back_whatever_the_layout() {
    let (rig, grant, frame) = laid_out();
    click_ref(&rig, &grant, &frame, "e0");
    let delete = rig.question().expect("asked about Delete");
    rig.controller.approve(THREAD, &delete).expect("the person's yes is taken");

    rig.ask(&Rig::person(), json!({ "v": 1, "op": "stop" }));
    let late = click_ref(&rig, &grant, &frame, "e0");
    assert_eq!(late["ok"], false, "{late}");

    let grant = rig.grant_for(THREAD, Authority::Do, 600_000);
    let frame = rig.look(THREAD, &grant)["frame"].clone();
    assert_eq!(code(&click_ref(&rig, &grant, &frame, "e0")), "needs_approval", "the old yes is gone with the lease");
    assert!(rig.fake.clicks().is_empty());
}

#[test]
fn an_element_that_was_not_told_at_all_is_not_put_to_a_yes_and_nothing_is_done_to_it() {
    let rig = Rig::over(Fake::new("Fixture"));
    rig.fake.add(Element::new("", ""));
    let grant = rig.grant_for(THREAD, Authority::Do, 600_000);
    rig.needs_approval_for(&[""]);
    let frame = rig.look(THREAD, &grant)["frame"].clone();
    for _ in 0..2 {
        let reply = click_ref(&rig, &grant, &frame, "e4");
        assert_eq!((reply["ok"].clone(), code(&reply)), (json!(false), Code::Denied.word()), "{reply}");
    }
    assert_eq!(questions(&rig), 0, "the person is not asked for what a yes cannot be for");
    assert!(rig.fake.clicks().is_empty());
}

/// Two buttons that are called Remove and stand one above the other, lent for ten minutes, where the policy asks before anything is done to either.
fn twins() -> (Rig, Grant, Value) {
    let fake = Fake::new("Fixture");
    for gone in ["Save", "Delete", "Name", "Password"] {
        fake.without(gone);
    }
    fake.add(Element::new("button", "Remove").at(10.0, 20.0));
    fake.add(Element::new("button", "Remove").at(10.0, 60.0));
    let rig = Rig::over(fake);
    let grant = rig.grant_for(THREAD, Authority::Do, 600_000);
    rig.needs_approval_for(&["Remove"]);
    let frame = rig.look(THREAD, &grant)["frame"].clone();
    (rig, grant, frame)
}

#[test]
fn a_yes_is_not_spent_on_an_element_of_the_same_kind_and_name_that_stands_elsewhere() {
    let (rig, grant, frame) = twins();
    assert_eq!(code(&click_ref(&rig, &grant, &frame, "e0")), "needs_approval");
    let top = rig.question().expect("the person is asked about the one on top");
    rig.controller.approve(THREAD, &top).expect("the person's yes is taken");

    // The tree was laid out again with the same frame, and e0 is the one that was below: nothing but its place tells it from the one that was said yes to.
    rig.fake.reverse();
    let again = click_ref(&rig, &grant, &frame, "e0");
    assert_eq!(code(&again), "needs_approval", "{again}");
    assert!(rig.fake.clicks().is_empty(), "the window is not touched: {:?}", rig.fake.clicks());
    let seen_by_policy = rig.asked.locked().last().cloned().expect("the policy was asked");
    assert!(seen_by_policy["host"]["approval"].is_null(), "the yes was not given to the policy for another element: {seen_by_policy}");
    assert_eq!(questions(&rig), 2, "the person is asked about what is there now");

    // The yes to the one on top is kept for it, and spent once.
    rig.fake.reverse();
    let done = click_ref(&rig, &grant, &frame, "e0");
    assert_eq!(done["ok"], true, "{done}");
    assert_eq!(rig.fake.clicks(), ["Remove"]);
    assert_eq!(code(&click_ref(&rig, &grant, &done["frame"], "e0")), "needs_approval", "that yes is spent");
    assert_eq!(rig.fake.clicks(), ["Remove"]);
}

#[test]
fn a_yes_is_spent_once_on_the_element_that_stood_where_it_was_asked_when_nothing_moved() {
    let (rig, grant, frame) = twins();
    assert_eq!(code(&click_ref(&rig, &grant, &frame, "e1")), "needs_approval");
    let below = rig.question().expect("the person is asked about the one below");
    // Another one is asked about meanwhile, and the person answers the one that they were shown last.
    assert_eq!(code(&click_ref(&rig, &grant, &frame, "e0")), "needs_approval");
    assert!(rig.controller.approve(THREAD, &below).is_err(), "the question about the one below was taken back");
    let top = rig.question().expect("the person is asked about the one on top");
    rig.controller.approve(THREAD, &top).expect("the person's yes is taken");

    // It is for the one on top, though the one below has the same words, and for nothing else.
    assert_eq!(code(&click_ref(&rig, &grant, &frame, "e1")), "needs_approval");
    assert!(rig.fake.clicks().is_empty());
    let done = click_ref(&rig, &grant, &frame, "e0");
    assert_eq!(done["ok"], true, "{done}");
    assert_eq!(rig.fake.clicks(), ["Remove"]);
}

/// A policy that asks in the words it is given, so that a test can make the same thing graver between the question and the doing.
fn words_of_the_policy(rig: &Rig, words: &Arc<Mutex<String>>) {
    let words = words.clone();
    *rig.policy.locked() = Some(Arc::new(move |request: &Value| {
        if request["host"]["approval"].is_null() {
            Response::no(Code::NeedsApproval, words.locked().clone())
        } else {
            Response::yes("allowed")
        }
    }));
}

fn why_of_the_last_question(rig: &Rig) -> Option<String> {
    rig.told().into_iter().rev().find_map(|event| match event {
        Event::Approval { why, .. } => Some(why),
        _ => None,
    })
}

#[test]
fn a_yes_is_for_what_the_policy_said_it_does_and_not_for_the_same_thing_said_to_be_graver() {
    let (rig, grant, frame) = laid_out();
    let words = Arc::new(Mutex::new("this sends something and cannot be taken back".to_string()));
    words_of_the_policy(&rig, &words);

    assert_eq!(code(&click_ref(&rig, &grant, &frame, "e0")), "needs_approval");
    let sends = rig.question().expect("the person is asked");
    rig.controller.approve(THREAD, &sends).expect("the person's yes is taken");

    // The policy asks for the same click in other words now: it is another thing that the person was not asked, so it is asked, in those words.
    *words.locked() = "this deletes something and cannot be taken back".to_string();
    let again = click_ref(&rig, &grant, &frame, "e0");
    assert_eq!(code(&again), "needs_approval", "{again}");
    assert!(rig.fake.clicks().is_empty(), "nothing was done on a yes to what was said to be another thing: {:?}", rig.fake.clicks());
    assert_eq!(why_of_the_last_question(&rig).as_deref(), Some("this deletes something and cannot be taken back"));
    assert_eq!(questions(&rig), 2);

    // Their yes to that is for that, once.
    let deletes = rig.question().expect("the person is asked in the new words");
    assert_ne!(deletes, sends);
    rig.controller.approve(THREAD, &deletes).expect("the person's yes is taken");
    let done = click_ref(&rig, &grant, &frame, "e0");
    assert_eq!(done["ok"], true, "{done}");
    assert_eq!(rig.fake.clicks(), ["Delete"]);
    assert_eq!(code(&click_ref(&rig, &grant, &done["frame"], "e0")), "needs_approval", "that yes is spent");
}

#[test]
fn a_yes_is_spent_when_the_policy_asks_in_the_words_that_it_asked_in() {
    let (rig, grant, frame) = laid_out();
    let words = Arc::new(Mutex::new("this sends something and cannot be taken back".to_string()));
    words_of_the_policy(&rig, &words);
    click_ref(&rig, &grant, &frame, "e0");
    let id = rig.question().expect("the person is asked");
    rig.controller.approve(THREAD, &id).expect("the person's yes is taken");
    let done = click_ref(&rig, &grant, &frame, "e0");
    assert_eq!(done["ok"], true, "{done}");
    assert_eq!(questions(&rig), 1, "nobody is asked twice for what was said yes to");
}

#[test]
fn a_no_after_a_yes_that_was_not_yet_used_takes_the_yes_back_and_the_agent_is_told_no() {
    let (rig, grant, frame) = laid_out();
    click_ref(&rig, &grant, &frame, "e0");
    let id = rig.question().expect("the person is asked");
    rig.controller.approve(THREAD, &id).expect("the person's yes is taken");
    rig.controller.decline(THREAD, &id).expect("the person's no is taken");
    assert!(rig.told().iter().any(|event| matches!(event, Event::Declined { id: said, .. } if *said == id)));

    let late = click_ref(&rig, &grant, &frame, "e0");
    assert_eq!((late["ok"].clone(), code(&late)), (json!(false), Code::Denied.word()), "{late}");
    assert!(rig.fake.clicks().is_empty());
    let seen_by_policy = rig.asked.locked().last().cloned().expect("the policy was asked");
    assert!(seen_by_policy["host"]["approval"].is_null(), "the yes that was taken back was not given to the policy: {seen_by_policy}");
    assert!(rig.controller.approve(THREAD, &id).is_err(), "a question that was said no to is not said yes to later");

    // A yes that was used has nothing left to take back.
    let (rig, grant, frame) = laid_out();
    click_ref(&rig, &grant, &frame, "e0");
    let id = rig.question().expect("the person is asked");
    rig.controller.approve(THREAD, &id).expect("the person's yes is taken");
    let done = click_ref(&rig, &grant, &frame, "e0");
    assert_eq!(done["ok"], true, "{done}");
    assert!(rig.controller.decline(THREAD, &id).is_err(), "the yes was used: there is nothing to take back");
    assert_eq!(rig.fake.clicks(), ["Delete"]);
}
