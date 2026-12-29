//! Showing is not doing: what each kind of request reaches the backend as, and what the person's window is told of it.

use super::fake::Fake;
use super::rig::Rig;
use super::route::Intent;
use super::{Action, Authority, Code, Ended, Event, Op, Pause, Rect, Request, Target};
use crate::unpoisoned::Locked as _;
use serde_json::{Value, json};
use std::sync::Arc;

fn selector(name: &str) -> Value {
    json!({ "role": "button", "name": name })
}

/// A `show` or an `act` of the element called `name`, on `frame`.
fn aimed(op: &str, grant: &super::Grant, frame: &Value, name: &str, action: Option<Value>) -> Value {
    let mut request = json!({
        "v": 1, "op": op, "lease": grant.lease, "window": grant.window, "generation": grant.generation, "frame": frame,
        "selector": selector(name),
    });
    if let Some(action) = action {
        request["action"] = action;
    }
    request
}

#[test]
fn pointing_is_a_show_with_no_action_and_nothing_is_touched() {
    let rig = Rig::new();
    let grant = rig.grant("thread-1", Authority::Do);
    let seen = rig.look("thread-1", &grant);
    let reply = rig.ask(&Rig::agent("thread-1"), aimed("show", &grant, &seen["frame"], "Save", None));
    assert_eq!(reply["ok"], true, "{reply}");
    assert_eq!(rig.fake.shown(), ["Save"]);
    assert!(rig.fake.clicks().is_empty() && rig.fake.typed().is_empty(), "pointing at an element is not working it");
    let told = rig.told();
    assert!(matches!(told.last(), Some(Event::Pointed { thread, target, .. }) if thread == "thread-1" && target.name == "Save"), "{told:?}");
    assert!(!told.iter().any(|event| matches!(event, Event::Worked { .. })));
    // What the backend was asked is the intent's: a show, and nothing in it that does.
    let sent: Vec<Value> = rig.fake.seen().into_iter().filter(|request| request["op"] == "show").collect();
    assert_eq!(sent.len(), 1);
    assert!(sent[0].get("action").is_none(), "{}", sent[0]);
}

#[test]
fn working_is_one_action_and_is_told_by_its_kind_and_never_by_its_text() {
    let rig = Rig::new();
    let grant = rig.grant("thread-1", Authority::Do);
    let mut frame = rig.look("thread-1", &grant)["frame"].clone();
    let agent = Rig::agent("thread-1");
    let click = rig.ask(&agent, aimed("act", &grant, &frame, "Save", Some(json!("click"))));
    assert_eq!(click["ok"], true, "{click}");
    frame = click["frame"].clone();
    let name = json!({ "role": "textfield", "name": "Name" });
    let mut typed = aimed("act", &grant, &frame, "Name", Some(json!({ "kind": "type", "text": "hunter2 is not a password" })));
    typed["selector"] = name;
    assert_eq!(rig.ask(&agent, typed)["ok"], true);
    let told = rig.told();
    let worked: Vec<(&str, &str)> = told
        .iter()
        .filter_map(|event| match event {
            Event::Worked { kind, target, .. } => Some((*kind, target.name.as_str())),
            _ => None,
        })
        .collect();
    assert_eq!(worked, [("click", "Save"), ("type", "Name")]);
    assert!(!format!("{told:?}").contains("hunter2"), "what is typed is not in what is told");
}

#[test]
fn what_happens_is_told_in_the_order_it_happens_in() {
    let rig = Rig::new();
    let grant = rig.grant("thread-1", Authority::Do);
    let agent = Rig::agent("thread-1");
    let frame = rig.look("thread-1", &grant)["frame"].clone();
    rig.ask(&agent, aimed("show", &grant, &frame, "Save", None));
    let clicked = rig.click("thread-1", &grant, &frame, "Save");
    rig.ask(&agent, json!({ "v": 1, "op": "pause", "lease": grant.lease }));
    rig.controller.resume("thread-1").unwrap();
    assert_eq!(rig.look("thread-1", &grant)["frame"], clicked["frame"], "nothing changed meanwhile");
    rig.ask(&Rig::person(), json!({ "v": 1, "op": "stop" }));
    let kinds: Vec<&str> = rig
        .told()
        .iter()
        .map(|event| match event {
            Event::Lent { .. } => "lent",
            Event::Looked { .. } => "looked",
            Event::Pointed { .. } => "pointed",
            Event::Worked { .. } => "worked",
            Event::Held { .. } => "held",
            Event::Resumed { .. } => "resumed",
            Event::Ended { .. } => "ended",
            Event::Refused { .. } => "refused",
            Event::Approval { .. } => "asked",
            Event::Approved { .. } => "approved",
            Event::Declined { .. } => "declined",
            Event::Withdrawn { .. } => "withdrawn",
        })
        .collect();
    assert_eq!(kinds, ["lent", "looked", "pointed", "worked", "held", "resumed", "looked", "ended"]);
    let told = rig.told();
    assert!(matches!(&told[4], Event::Held { why: Pause::Agent, .. }));
    assert!(matches!(&told[7], Event::Ended { why: Ended::Stopped, .. }));
    assert!(told.iter().all(|event| event.thread() == "thread-1"));
}

#[test]
fn a_show_or_an_act_that_is_not_done_is_told_with_its_code_and_nothing_else() {
    let rig = Rig::new();
    let grant = rig.grant("thread-1", Authority::View);
    let seen = rig.look("thread-1", &grant);
    let agent = Rig::agent("thread-1");
    let reply = rig.ask(&agent, aimed("act", &grant, &seen["frame"], "Save", Some(json!("click"))));
    assert_eq!(reply["code"], "view_only");
    // A look is allowed to a lease for looking, and so is a point; neither is told as a refusal.
    assert_eq!(rig.ask(&agent, aimed("show", &grant, &seen["frame"], "Save", None))["ok"], true);
    *rig.verdict.locked() = super::Response::no(Code::Denied, "not this one");
    let denied = rig.ask(&agent, aimed("show", &grant, &seen["frame"], "Delete", None));
    assert_eq!(denied["code"], "denied");
    let refused: Vec<(Op, Code, String)> = rig
        .told()
        .into_iter()
        .filter_map(|event| match event {
            Event::Refused { op, code, reason, .. } => Some((op, code, reason)),
            _ => None,
        })
        .collect();
    assert_eq!(refused.len(), 2, "{refused:?}");
    assert_eq!((refused[0].0, refused[0].1), (Op::Act, Code::ViewOnly));
    assert_eq!((refused[1].0, refused[1].1, refused[1].2.as_str()), (Op::Show, Code::Denied, "not this one"));
    assert!(rig.fake.clicks().is_empty());
}

#[test]
fn a_listener_that_panics_breaks_nothing_and_the_others_still_hear() {
    let rig = Rig::new();
    rig.controller.subscribe(|_| panic!("a listener that is not well"));
    let heard = Arc::new(std::sync::Mutex::new(0usize));
    rig.controller.subscribe({
        let heard = heard.clone();
        move |_| *heard.locked() += 1
    });
    let grant = rig.grant("thread-1", Authority::Do);
    let reply = rig.look("thread-1", &grant);
    assert_eq!(reply["ok"], true, "{reply}");
    assert_eq!(*heard.locked(), 2, "lent and looked");
    assert_eq!(rig.told().len(), 2);
}

#[test]
fn a_listener_may_ask_the_controller_anything_and_is_not_asked_inside_a_lock() {
    let rig = Rig::new();
    let controller = rig.controller.clone();
    // The person's strip: on the first thing the agent works, the person stops it.
    rig.controller.subscribe(move |event| {
        if matches!(event, Event::Worked { .. }) {
            controller.handle(&Rig::person(), &json!({ "v": 1, "op": "stop" }));
            let _ = controller.lease_of("thread-1");
        }
    });
    let grant = rig.grant("thread-1", Authority::Do);
    let frame = rig.look("thread-1", &grant)["frame"].clone();
    let reply = rig.click("thread-1", &grant, &frame, "Save");
    assert_eq!(reply["ok"], true, "{reply}");
    assert_eq!(rig.controller.lease_of("thread-1"), None, "the person's stop, asked from inside the listener, was carried out");
    let told = rig.told();
    let last_two: Vec<bool> = told.iter().rev().take(2).map(|event| matches!(event, Event::Ended { .. })).collect();
    assert_eq!(last_two, [true, false], "the end comes after the work it ended: {told:?}");
}

#[test]
fn only_what_the_intent_says_reaches_the_backend() {
    let rig = Rig::new();
    let grant = rig.grant("thread-1", Authority::Do);
    let seen = rig.look("thread-1", &grant);
    let agent = Rig::agent("thread-1");
    // A look that says what it would do is a look: the backend is never given the action.
    let mut dry = aimed("preview", &grant, &seen["frame"], "Save", Some(json!("click")));
    dry["frame"] = seen["frame"].clone();
    let reply = rig.ask(&agent, dry);
    assert_eq!(reply["ok"], true, "{reply}");
    assert_eq!(reply["evidence"]["target"]["name"], "Save");
    assert!(rig.fake.clicks().is_empty());
    assert!(rig.fake.seen().iter().all(|request| request.get("action").is_none()), "no look carries an action");
    let click = rig.ask(&agent, aimed("act", &grant, &seen["frame"], "Save", Some(json!("click"))));
    assert_eq!(click["ok"], true, "{click}");
    let acts: Vec<Value> = rig.fake.seen().into_iter().filter(|request| request["op"] == "act").collect();
    assert_eq!(acts.len(), 1);
    assert_eq!(acts[0]["action"], json!({ "kind": "click" }));
}

#[test]
fn an_intent_is_read_from_the_op_and_forwards_only_its_own_keys() {
    assert_eq!(Intent::of(&Request::of(Op::Preview)), Intent::Look);
    let show = Request::of(Op::Show);
    assert_eq!(Intent::of(&show), Intent::Point);
    let act = Request { action: Some(Action::Click), ..Request::of(Op::Act) };
    assert_eq!(Intent::of(&act), Intent::Work(Action::Click));
    // Whatever a request holds, a look and a point forward no action, and work forwards its own.
    let sloppy = Request { action: Some(Action::Click), ..Request::of(Op::Show) };
    assert_eq!(Intent::of(&sloppy).forward(&sloppy).action, None);
    assert_eq!(Intent::of(&sloppy).op(), Op::Show);
    assert_eq!(Intent::Look.forward(&act).action, None);
    assert_eq!(Intent::of(&act).forward(&act).action, Some(Action::Click));
    assert_eq!(Intent::Look.forward(&act).op, Op::Preview);
}

#[test]
fn a_target_is_what_the_backend_said_and_a_silence_is_not_safe() {
    let said = Target::of(&json!({ "role": "button", "name": "Save", "secure": false, "rect": { "x": 1.0, "y": 2.0, "w": 30.0, "h": 4.0 } }));
    assert_eq!((said.role.as_str(), said.name.as_str(), said.secure), ("button", "Save", false));
    assert_eq!(said.rect, Some(Rect { x: 1.0, y: 2.0, w: 30.0, h: 4.0 }), "a whole rect is kept");
    let silent = Target::of(&json!({ "role": "textfield", "rect": { "x": 1.0, "y": 2.0 } }));
    assert!(silent.secure, "a backend that does not say a field is plain has not said so");
    assert_eq!(silent.rect, None, "half a rect is none");
    assert_eq!(Target::of(&json!(null)), Target { secure: true, ..Target::default() });
}

/// What the strip is told to ring for a point at Save in a window that says `said` of the element it marked (nothing, if it says nothing), and what the agent was answered.
fn rung_for(said: Option<Value>) -> (Option<Rect>, Value) {
    let fake = Fake::new("Fixture");
    let rig = Rig::over(match said {
        Some(facts) => fake.with_mark(facts),
        None => fake,
    });
    let grant = rig.grant("thread-1", Authority::View);
    let frame = rig.look("thread-1", &grant)["frame"].clone();
    let shown = rig.ask(&Rig::agent("thread-1"), aimed("show", &grant, &frame, "Save", None));
    assert_eq!(shown["ok"], true, "{shown}");
    let ringed = rig.told().into_iter().rev().find_map(|event| match event {
        Event::Pointed { target, .. } => Some(target.rect),
        _ => None,
    });
    (ringed.expect("the point was told"), shown)
}

fn mark(role: &str, name: &str, secure: Option<bool>, rect: Option<Value>) -> Value {
    let mut facts = json!({ "role": role, "name": name });
    if let Some(secure) = secure {
        facts["secure"] = json!(secure);
    }
    if let Some(rect) = rect {
        facts["rect"] = rect;
    }
    facts
}

#[test]
fn a_point_is_rung_where_the_window_drew_its_mark_and_only_for_the_element_that_was_let_through() {
    let there = json!({ "x": 2468.0, "y": 1357.0, "w": 60.0, "h": 22.0 });
    let moved = Rect { x: 2468.0, y: 1357.0, w: 60.0, h: 22.0 };
    let looked = Rect { x: 10.0, y: 20.0, w: 80.0, h: 24.0 };

    assert_eq!(rung_for(None).0, Some(looked), "a window that says nothing of its mark leaves what the lookup named");
    let (ringed, answered) = rung_for(Some(mark("button", "Save", Some(false), Some(there.clone()))));
    assert_eq!(ringed, Some(moved), "the place of the mark is the window's word, and it replaces the lookup's");
    let text = answered.to_string();
    assert!(!text.contains("2468") && !text.contains("1357") && !text.contains("rect"), "the agent is not told where: {text}");

    for (why, facts) in [
        ("another element", mark("button", "Delete", Some(false), Some(there.clone()))),
        ("another kind of element", mark("textfield", "Save", Some(false), Some(there.clone()))),
        ("one that holds a secret", mark("button", "Save", Some(true), Some(there.clone()))),
        ("one that does not say whether it does", mark("button", "Save", None, Some(there.clone()))),
        ("no place", mark("button", "Save", Some(false), None)),
        ("half a place", mark("button", "Save", Some(false), Some(json!({ "x": 2468.0, "y": 1357.0 })))),
    ] {
        assert_eq!(rung_for(Some(facts)).0, None, "{why}: nothing is rung, and not where the lookup said either");
    }
}

#[test]
fn a_thread_that_is_not_the_one_in_the_events_hears_none_of_its_own() {
    let rig = Rig::new();
    rig.open("thread-2");
    let grant = rig.grant("thread-1", Authority::Do);
    rig.look("thread-1", &grant);
    let mine: Vec<&'static str> = rig
        .told()
        .iter()
        .filter(|event| event.thread() == "thread-2")
        .map(|_| "thread-2")
        .collect();
    assert!(mine.is_empty(), "nothing happened to the second Thread");
    // The refusal the second Thread meets is its own event.
    let refused = rig.ask(&Rig::agent("thread-2"), aimed("act", &grant, &json!("f1"), "Save", Some(json!("click"))));
    assert_eq!(refused["ok"], false);
    assert!(rig.told().iter().any(|event| matches!(event, Event::Refused { thread, .. } if thread == "thread-2")));
}

#[test]
fn an_adapter_reads_back_the_request_and_the_host_beside_it_and_refuses_a_call_with_no_host() {
    let rig = Rig::new();
    let grant = rig.grant("thread-1", Authority::Do);
    let seen = rig.look("thread-1", &grant);
    rig.ask(&Rig::agent("thread-1"), aimed("show", &grant, &seen["frame"], "Save", None));
    let sent = rig.fake.seen();
    assert!(sent.len() >= 3, "{sent:?}");
    for call in &sent {
        let (request, host) = Request::unforwarded(call).expect("what the controller forwards reads back");
        assert_eq!(request.op.word(), call["op"]);
        assert_eq!(host.thread, "thread-1");
    }
    let (request, host) = Request::unforwarded(sent.last().unwrap()).unwrap();
    assert_eq!((request.op, host.target.map(|target| target["name"].clone())), (Op::Show, Some(json!("Save"))));
    // What an agent says by itself has no host, and a host in its own words is not one: it is not read.
    let by_itself = aimed("show", &grant, &seen["frame"], "Save", None);
    assert_eq!(Request::unforwarded(&by_itself).unwrap_err().code, Code::NotConnected);
    let mut claiming = by_itself;
    claiming["host"] = json!({ "thread": "thread-1", "caller": "person", "now_ms": 1 });
    assert!(Request::unforwarded(&claiming).is_ok(), "a whole host is read where it stands: only the controller is trusted to write one");
    assert_eq!(rig.ask(&Rig::agent("thread-1"), claiming)["code"], "bad_request", "and the door refuses the key");
}

#[test]
fn a_person_looks_and_points_and_working_a_window_is_the_agents_alone() {
    let rig = Rig::new();
    let grant = rig.grant("thread-1", Authority::Do);
    let person = super::Asker::new("thread-1", super::Caller::Person);
    let looked = rig.ask(&person, json!({ "v": 1, "op": "preview", "lease": grant.lease, "window": grant.window, "generation": grant.generation }));
    assert_eq!(looked["ok"], true, "{looked}");
    let frame = looked["frame"].clone();
    assert_eq!(rig.ask(&person, aimed("show", &grant, &frame, "Save", None))["ok"], true);

    let replay = json!({
        "v": 1, "op": "replay", "lease": grant.lease, "window": grant.window, "generation": grant.generation,
        "recipe": [{ "selector": selector("Save"), "action": "click" }],
    });
    for request in [aimed("act", &grant, &frame, "Save", Some(json!("click"))), replay] {
        let refused = rig.ask(&person, request);
        assert_eq!((refused["ok"].clone(), refused["code"].clone()), (json!(false), json!("denied")), "{refused}");
    }
    assert!(rig.fake.clicks().is_empty(), "nothing was worked on the person's words");

    // The same words from the agent are the agent's act, with every check it has.
    let done = rig.ask(&Rig::agent("thread-1"), aimed("act", &grant, &frame, "Save", Some(json!("click"))));
    assert_eq!(done["ok"], true, "{done}");
    assert_eq!(rig.fake.clicks(), ["Save"]);
}
