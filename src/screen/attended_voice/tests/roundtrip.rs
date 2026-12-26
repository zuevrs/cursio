//! The words round the real controller over the fake window of the boundary: what the voice asks for is a request that the controller takes as its own, and what is done is
//! what was said and no more.

use super::*;
use crate::screen::attended;
use crate::screen::attended::fake::{Element, Fake};
use crate::screen::attended::rig::Rig;

/// A window with an error in it, over the controller.
pub(super) fn rig() -> Rig {
    Rig::over(Fake::new("Fixture").with_element(Element::new("alert", "Error: could not save")))
}

/// The person in the Thread `t1`: what the voice's requests are asked as.
pub(super) fn person() -> attended::Asker {
    attended::Asker::new("t1", attended::Caller::Person)
}

/// The host's facts: the Thread, the person, the lease as the controller holds it (held back or not) and the last look at the window when there was one.
pub(super) fn host_of(grant: &attended::Grant, authority: &str, held: bool, looked: Option<&Value>) -> Value {
    let frame = looked.and_then(|looked| looked["frame"].as_str());
    let mut host = json!({"thread": "t1", "caller": "person", "now_ms": 1_000, "lease": {
        "id": grant.lease, "thread": "t1", "window": grant.window, "generation": grant.generation, "frame": frame,
        "scope": "window", "authority": authority, "left_ms": 60_000, "paused": held}});
    if let (Some(looked), Some(frame)) = (looked, frame) {
        host["seen"] = json!({"frame": frame, "tree": looked["tree"]});
    }
    host
}

/// What the host asks the voice when the person has said `text` whole.
pub(super) fn spoken(grant: &attended::Grant, authority: &str, looked: Option<&Value>, text: &str) -> Value {
    json!({"v": 1, "host": host_of(grant, authority, false, looked), "utterance": {"kind": "final", "text": text, "capture": "c1"}})
}

#[test]
fn show_the_error_goes_round_the_controller_and_points_with_no_input() {
    let rig = rig();
    let grant = rig.grant("t1", attended::Authority::View);
    let looked = rig.look("t1", &grant);
    assert_eq!(looked["ok"], json!(true), "{looked}");

    let out = handle(&spoken(&grant, "view", Some(&looked), "Покажи ошибку"));
    assert_eq!((route(&out), why_of(&out)), ("ask", "show_error"), "{out}");
    assert!(attended::Request::parse(&out["request"]).is_ok(), "the boundary reads what the voice asks: {}", out["request"]);

    let reply = rig.ask(&person(), out["request"].clone());
    assert_eq!(reply["ok"], json!(true), "{reply}");
    assert_eq!(rig.fake.shown(), vec!["Error: could not save".to_string()]);
    assert!(rig.fake.clicks().is_empty() && rig.fake.typed().is_empty(), "pointing made no input");
    assert!(rig.told().iter().any(|event| matches!(event, attended::Event::Pointed { thread, .. } if thread == "t1")), "the window was told");
}

#[test]
fn with_no_look_the_voice_asks_for_one_first_and_then_points() {
    let rig = rig();
    let grant = rig.grant("t1", attended::Authority::View);
    let first = handle(&spoken(&grant, "view", None, "show the error"));
    assert_eq!((route(&first), why_of(&first), first["next"].as_str()), ("ask", "look_first", Some("ask_again")), "{first}");
    assert!(attended::Request::parse(&first["request"]).is_ok(), "{}", first["request"]);
    let looked = rig.ask(&person(), first["request"].clone());
    assert_eq!(looked["ok"], json!(true), "{looked}");
    assert!(rig.fake.shown().is_empty(), "nothing was pointed at by looking");

    let again = handle(&spoken(&grant, "view", Some(&looked), "show the error"));
    assert_eq!(why_of(&again), "show_error", "{again}");
    let reply = rig.ask(&person(), again["request"].clone());
    assert_eq!(reply["ok"], json!(true), "{reply}");
    assert_eq!(rig.fake.shown().len(), 1);
}

#[test]
fn a_look_that_is_out_of_date_is_not_pointed_at() {
    let rig = rig();
    let grant = rig.grant("t1", attended::Authority::View);
    let looked = rig.look("t1", &grant);
    let out = handle(&spoken(&grant, "view", Some(&looked), "покажи ошибку"));
    // The window changed after the look: what the voice asks is a frame that is not the window's now.
    rig.fake.change();
    let reply = rig.ask(&person(), out["request"].clone());
    assert_eq!(reply["ok"], json!(false), "{reply}");
    assert!(rig.fake.shown().is_empty());
}

#[test]
fn stop_goes_round_the_controller_and_takes_the_lease_back() {
    let rig = rig();
    let grant = rig.grant("t1", attended::Authority::Do);
    let out = handle(&spoken(&grant, "do", None, "Стоп"));
    assert_eq!((route(&out), why_of(&out)), ("ask", "stop"), "{out}");
    assert!(attended::Request::parse(&out["request"]).is_ok(), "{}", out["request"]);

    let reply = rig.ask(&person(), out["request"].clone());
    assert_eq!(reply["ok"], json!(true), "{reply}");
    assert_eq!(rig.controller.lease_of("t1"), None, "the lease is taken back");
    assert_eq!(rig.fake.stops(), 1, "what was queued is dropped");
    assert!(rig.fake.clicks().is_empty() && rig.fake.typed().is_empty());
}

#[test]
fn the_voice_of_an_agent_or_a_bot_is_not_the_persons() {
    let rig = rig();
    let grant = rig.grant("t1", attended::Authority::Do);
    for caller in ["agent", "bot"] {
        let mut request = spoken(&grant, "do", None, "Стоп");
        request["host"]["caller"] = json!(caller);
        let out = handle(&request);
        assert_eq!((route(&out), code_of(&out)), ("refuse", "needs_person"), "{caller}");
        assert!(out.get("request").is_none(), "{caller}");
    }
}

#[test]
fn every_code_the_voice_refuses_with_is_one_of_the_boundarys() {
    use super::super::decide::why;
    use super::super::wire::refusal;
    for refused in [
        refusal::NOT_AN_OBJECT,
        refusal::NOT_V1,
        refusal::UNKNOWN_KEY,
        refusal::CLAIM,
        refusal::NOT_A_REQUEST_DOOR,
        refusal::NO_HOST,
        refusal::BAD_HOST,
        refusal::BAD_ID,
        refusal::BAD_NUMBER,
        refusal::BAD_LEASE,
        refusal::BAD_PENDING,
        refusal::BAD_SEEN,
        refusal::BAD_UTTERANCE,
        refusal::NEEDS_PERSON,
        why::VIEW_ONLY,
        why::HELD,
    ] {
        let code = refused.code.unwrap_or_default();
        assert!(attended::Code::parse(code).is_some(), "{} is refused with `{code}`, which the boundary has no word for", refused.token);
    }
}

#[test]
fn one_correction_one_point_and_no_input_after_revocation() {
    let rig = Rig::over(Fake::new("Fixture").with_element(Element::new("button", "Retry")));
    let grant = rig.grant("t1", attended::Authority::View);
    rig.look("t1", &grant);
    let hear = |text: &str| {
        let turn = json!({"kind": "final", "source": "typed", "text": text});
        rig.controller.hear(&handle, "t1", &turn, None)
    };
    hear("button save, no, the last button");
    assert_eq!(rig.fake.shown(), vec!["Retry".to_string()]);
    hear("теперь первую кнопку");
    assert_eq!(rig.fake.shown(), vec!["Retry".to_string(), "Save".to_string()]);
    hear("отмени это");
    hear("then the last button");
    assert_eq!(rig.fake.shown().len(), 2);
    assert!(rig.fake.clicks().is_empty());
}
