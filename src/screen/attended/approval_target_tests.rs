//! A yes is for the element that the person was shown, by what it is and what it is called: not only for the place that the agent pointed at, which a window that
//! lays its elements out again fills with another one.

use super::approval::{fingerprint, is_told_apart};
use super::fake::{Element, Fake};
use super::rig::Rig;
use super::{Action, Authority, Code, Event, Grant, Op, Request, Selector, Target};
use crate::unpoisoned::Locked as _;
use serde_json::{Value, json};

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
    let delete = fingerprint(&request("e0"), &element("button", "Delete"));
    assert_eq!(delete, fingerprint(&request("e0"), &element("button", "Delete")));
    assert_ne!(delete, fingerprint(&request("e0"), &element("button", "Send")), "another name");
    assert_ne!(delete, fingerprint(&request("e0"), &element("textfield", "Delete")), "another kind");
    assert_ne!(delete, fingerprint(&request("e1"), &element("button", "Delete")), "another pointing");
    // Where the element is drawn is not what it is: a yes does not depend on it.
    let moved = Target { rect: Some(super::Rect { x: 1.0, y: 2.0, w: 3.0, h: 4.0 }), ..element("button", "Delete") };
    assert_eq!(delete, fingerprint(&request("e0"), &moved));
    // Two elements never come out as one string, whatever their words hold.
    assert_ne!(fingerprint(&request("e0"), &element("a\nb", "c")), fingerprint(&request("e0"), &element("a", "b\nc")));
    assert_ne!(fingerprint(&request("e0"), &element("ab", "c")), fingerprint(&request("e0"), &element("a", "bc")));
    assert_ne!(fingerprint(&request("e0"), &element("a", "")), fingerprint(&request("e0"), &element("", "a")));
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
