//! A press that the platform refused is not tried again, by any way of asking, until the person asks the agent something new.
//!
//! The person asks for one press and the window cannot make it: another window is over the button. What the agent does next, in the same breath, is not what the person asked for: the same press by
//! another selector, another element, a key, a replay. The controller holds all of it, and the person's next request to the agent (the last words of a talk, a typed message, a message with files)
//! puts the refusal down. Looking is never held, and nothing is retried by the controller itself. All of it is the controller over the stand-in window of `rig`: no window of the system, no agent
//! and no microphone.

use super::rig::Rig;
use super::{Adapter, Authority, Ears, Grant, Hearing, Mic};
use crate::screen::attended_voice;
use crate::unpoisoned::Locked as _;
use serde_json::{Value, json};
use std::sync::{Arc, Mutex};
use std::time::Duration;

const THREAD: &str = "thread-1";

/// Words that are talk to the agent and never a command, however far they have come.
const ORDER: &str = "I want you to save the file";

fn code(reply: &Value) -> &str {
    reply["code"].as_str().unwrap_or("none")
}

fn ears(rig: &Rig, thread: &str) -> Ears {
    let ears = Ears::new(rig.controller.clone(), Arc::new(attended_voice::handle), thread);
    // The agent is at rest, so that what the person says holds nothing back: what is tried here is the refusal, and not the hold of a talk.
    ears.agent_works(false);
    ears
}

/// A window lent for work, with another window over its Save button, and the agent has looked.
fn covered() -> (Rig, Grant, Value) {
    let rig = Rig::new();
    let grant = rig.grant_for(THREAD, Authority::Do, 600_000);
    rig.fake.cover("Save");
    let frame = rig.look(THREAD, &grant)["frame"].clone();
    (rig, grant, frame)
}

/// The press that the person asked for, which the platform refuses.
fn refused_press(rig: &Rig, grant: &Grant, frame: &Value) {
    let first = rig.click(THREAD, grant, frame, "Save");
    assert_eq!((first["ok"].clone(), code(&first)), (json!(false), "failed"), "{first}");
    assert!(rig.fake.clicks().is_empty(), "nothing was pressed");
}

fn replay(rig: &Rig, grant: &Grant) -> Value {
    rig.ask(&Rig::agent(THREAD), json!({ "v": 1, "op": "replay", "lease": grant.lease, "window": grant.window, "generation": grant.generation }))
}

#[test]
fn nothing_is_worked_after_a_refused_press_by_any_way_of_asking() {
    let (rig, grant, frame) = covered();
    refused_press(&rig, &grant, &frame);
    let (touched, asked) = (rig.fake.ops(), rig.asked.locked().len());
    let by_name = json!({ "role": "button", "name": "Save" });
    let ways: [(&str, Value, Value); 7] = [
        ("the same press again", by_name.clone(), json!({ "kind": "click" })),
        ("a selector with more in it", json!({ "role": "button", "name": "Save", "within": [{ "role": "toolbar", "name": "Main" }] }), json!({ "kind": "click" })),
        ("a selector of the name alone", json!({ "name": "Save" }), json!({ "kind": "click" })),
        ("another button", json!({ "role": "button", "name": "Delete" }), json!({ "kind": "click" })),
        ("a focus", by_name.clone(), json!({ "kind": "focus" })),
        ("a key", by_name, json!({ "kind": "key", "keys": ["return"] })),
        ("a word typed", json!({ "role": "textfield", "name": "Name" }), json!({ "kind": "type", "text": "x" })),
    ];
    for (way, selector, action) in ways {
        let said = rig.act(THREAD, &grant, &frame, selector, action);
        assert_eq!((said["ok"].clone(), code(&said)), (json!(false), "denied"), "{way}: {said}");
        assert!(said["reason"].as_str().is_some_and(|reason| !reason.is_empty()), "{way}: the agent is told why: {said}");
    }
    assert_eq!(rig.fake.ops(), touched, "the window was not asked anything, not even to find the element");
    assert_eq!(rig.asked.locked().len(), asked, "the policy was not asked");
    assert_eq!(rig.fake.ops().iter().filter(|op| *op == "act").count(), 1, "the window was asked to press once, and the press was not tried again");
    assert!(rig.fake.clicks().is_empty());
    assert!(rig.logged().contains("act click in Fixture: refused (denied)"), "{}", rig.logged());
}

#[test]
fn a_replay_is_held_at_its_first_step_and_makes_none() {
    let rig = Rig::new();
    let grant = rig.grant_for(THREAD, Authority::Do, 600_000);
    let seen = rig.look(THREAD, &grant);
    let done = rig.click(THREAD, &grant, &seen["frame"], "Delete");
    assert_eq!(done["ok"], true, "{done}");
    rig.fake.cover("Save");
    let frame = rig.look(THREAD, &grant)["frame"].clone();
    // This replay already has a successful first step. Blocking Save must leave exactly that one press.
    let blocked = rig.click(THREAD, &grant, &frame, "Save");
    assert_eq!((blocked["ok"].clone(), code(&blocked)), (json!(false), "failed"), "{blocked}");
    assert_eq!(rig.fake.clicks(), ["Delete"]);
    let replayed = replay(&rig, &grant);
    assert_eq!((replayed["ok"].clone(), code(&replayed)), (json!(false), "denied"), "{replayed}");
    assert_eq!((replayed["evidence"]["replayed"].clone(), replayed["evidence"]["of"].clone()), (json!(0), json!(1)), "{replayed}");
    assert_eq!(rig.fake.clicks(), ["Delete"], "the step that was done before is not done again");
}

#[test]
fn looking_and_pointing_are_still_allowed_and_a_press_is_not() {
    let (rig, grant, frame) = covered();
    refused_press(&rig, &grant, &frame);
    let seen = rig.look(THREAD, &grant);
    assert_eq!(seen["ok"], true, "{seen}");
    let point = json!({
        "v": 1, "op": "show", "thread": THREAD, "lease": grant.lease, "window": grant.window, "generation": grant.generation,
        "frame": seen["frame"], "selector": { "role": "button", "name": "Delete" },
    });
    let shown = rig.ask(&Rig::agent(THREAD), point);
    assert_eq!(shown["ok"], true, "{shown}");
    assert_eq!(rig.fake.shown(), ["Delete"]);
    assert_eq!(code(&rig.click(THREAD, &grant, &seen["frame"], "Delete")), "denied");
    assert!(rig.fake.clicks().is_empty());
}

#[test]
fn the_persons_next_request_to_the_agent_lets_it_press_again_and_the_window_is_asked_once_more() {
    type Ask = fn(&mut Ears);
    let requests: [(&str, Ask); 3] = [
        ("typed words", |ears| assert_eq!(ears.typed(ORDER), Hearing::Go)),
        ("the last words of a talk", |ears| {
            ears.opened("c1", Duration::ZERO);
            assert_eq!(ears.said("c1", ORDER), Hearing::Go);
        }),
        ("a message with files", |ears| ears.talked()),
    ];
    for (how, ask) in requests {
        let (rig, grant, frame) = covered();
        refused_press(&rig, &grant, &frame);
        assert_eq!(code(&rig.click(THREAD, &grant, &frame, "Save")), "denied", "{how}: held until the person asks");
        let mut ears = ears(&rig, THREAD);
        ask(&mut ears);
        // The window is still covered: the press is asked of it again, once, and refused again as before.
        let again = rig.click(THREAD, &grant, &frame, "Save");
        assert_eq!(code(&again), "failed", "{how}: {again}");
        assert_eq!(rig.fake.ops().iter().filter(|op| *op == "act").count(), 2, "{how}");
        assert_eq!(code(&rig.click(THREAD, &grant, &frame, "Save")), "denied", "{how}: refused again, so held again");
        // The person asks once more, and the window is free.
        ask(&mut ears);
        rig.fake.uncover("Save");
        let pressed = rig.click(THREAD, &grant, &frame, "Save");
        assert_eq!(pressed["ok"], true, "{how}: {pressed}");
        assert_eq!(rig.fake.clicks(), ["Save"], "{how}");
    }
}

/// What a front says of words, in the one shape that matters here.
fn says(route: &str, why: &str) -> Value {
    json!({ "v": 1, "ok": true, "route": route, "why": why, "consume": false })
}

// Mended to the new fact, over the rows that said otherwise: words that go on to the agent as a repeat, words that the front refuses and words that wait for the
// person on the screen are not a new request of the agent, and put nothing down. Only the words that the front calls plain talk to the agent do.
#[test]
fn only_plain_talk_to_the_agent_puts_a_refused_press_down() {
    let screen_asks = |consume: bool| {
        json!({
            "v": 1, "ok": true, "route": "ask", "why": "needs_authority", "consume": consume,
            "authority": { "needed": true, "scope": "window", "level": "do", "given": "on_screen" },
        })
    };
    let refuses = json!({ "v": 1, "ok": false, "code": "bad_request", "reason": "no", "route": "refuse", "why": "bad_host", "consume": false });
    let works_a_window = json!({ "v": 1, "ok": true, "route": "ask", "why": "do_it", "consume": true, "request": { "op": "act" } });
    let mut cases: Vec<(String, Value, &str, &str, bool)> = vec![
        ("plain talk".into(), says("pass", "not_for_the_screen"), "final", ORDER, true),
        ("plain talk, said over an agent at work".into(), says("pass", "talking_over"), "final", ORDER, true),
        ("a reason that is not known".into(), says("pass", "something_new"), "final", ORDER, false),
        ("words that the front refuses".into(), refuses, "final", ORDER, false),
        ("words that wait for the person on the screen".into(), screen_asks(false), "final", ORDER, false),
        ("words that only ask something of the screen".into(), screen_asks(true), "final", ORDER, false),
        ("words that ask for a window to be worked".into(), works_a_window, "final", ORDER, false),
        ("words that are old".into(), says("ignore", "stale"), "final", ORDER, false),
        ("words that may still change".into(), says("pass", "not_for_the_screen"), "partial", ORDER, false),
        ("no words".into(), says("pass", "not_for_the_screen"), "final", "", false),
        ("blanks".into(), says("pass", "not_for_the_screen"), "final", " \n\t ", false),
        ("an answer that is nonsense".into(), json!("nonsense"), "final", ORDER, false),
        ("no answer at all".into(), Value::Null, "final", ORDER, false),
    ];
    // Every reason of the front that says the words go on or to work, or have nothing to do with the window.
    for why in ["repeat", "repeat_fresh", "nothing_to_repeat", "not_held", "nothing_pending", "no_error_seen", "not_shared", "nothing_to_stop"] {
        cases.push((format!("words that are no talk: {why}"), says("pass", why), "final", ORDER, false));
    }
    for (name, answer, kind, text, puts_down) in cases {
        let (rig, grant, frame) = covered();
        refused_press(&rig, &grant, &frame);
        // The agent is at rest, so that nothing is held back by talk: what is tried here is the refusal alone.
        rig.controller.agent_works(THREAD, false);
        let front = move |_: &Value| {
            if answer.is_null() {
                panic!("the front fell");
            }
            answer.clone()
        };
        let _ = rig.controller.hear(&front, THREAD, &json!({ "kind": kind, "source": "typed", "text": text }), None);
        rig.fake.uncover("Save");
        let again = rig.click(THREAD, &grant, &frame, "Save");
        if puts_down {
            assert_eq!(again["ok"], true, "{name}: {again}");
        } else {
            assert_eq!(code(&again), "denied", "{name}: {again}");
        }
    }
}

#[test]
fn said_words_put_a_refused_press_down_only_if_they_began_after_it() {
    let (rig, grant, frame) = covered();
    let mut ears = ears(&rig, THREAD);
    ears.opened("c1", Duration::ZERO);
    ears.spoke("c1");
    refused_press(&rig, &grant, &frame);
    // The talk that was under way when the press was refused was said before it: it is no request after it.
    assert_eq!(ears.said("c1", ORDER), Hearing::Go);
    rig.fake.uncover("Save");
    assert_eq!(code(&rig.click(THREAD, &grant, &frame, "Save")), "denied");
    // The next talk of the same opening began after it, as its first sound says.
    ears.spoke("c1");
    assert_eq!(ears.said("c1", ORDER), Hearing::Go);
    let pressed = rig.click(THREAD, &grant, &frame, "Save");
    assert_eq!(pressed["ok"], true, "{pressed}");
}

#[test]
fn a_microphone_that_was_open_long_before_the_press_does_not_lock_the_person_out() {
    let (rig, grant, frame) = covered();
    let mut ears = ears(&rig, THREAD);
    ears.opened("c1", Duration::ZERO);
    rig.wait(120_000);
    refused_press(&rig, &grant, &frame);
    ears.agent_works(false);
    ears.spoke("c1");
    assert_eq!(ears.said("c1", ORDER), Hearing::Go);
    rig.fake.uncover("Save");
    let pressed = rig.click(THREAD, &grant, &frame, "Save");
    assert_eq!(pressed["ok"], true, "{pressed}");
}

#[test]
fn said_words_of_no_known_opening_or_of_another_one_put_nothing_down() {
    let front: Arc<dyn Adapter> = Arc::new(attended_voice::handle);
    let voice = |capture: &str| json!({ "kind": "final", "source": "voice", "text": ORDER, "capture": capture });
    let mic = |capture: &str| Mic { capture: capture.to_string(), latest: 0 };
    let typed = json!({ "kind": "final", "source": "typed", "text": ORDER });
    // Whether the host told of the opening c1, which is opened after the press was refused: words of it that began after the press would put it down, and none of these are.
    let ways: [(&str, Value, Option<Mic>, bool); 5] = [
        ("an opening that the host never told", voice("c1"), Some(mic("c1")), false),
        ("a voice with no microphone", voice("c1"), None, true),
        ("typed words that say they have a microphone", typed, Some(mic("c1")), true),
        ("an origin that is not known", json!({ "kind": "final", "source": "clipboard", "text": ORDER }), None, true),
        ("another opening than the one that is listened to", voice("c2"), Some(mic("c2")), true),
    ];
    for (way, said, mic, told) in ways {
        let (rig, grant, frame) = covered();
        refused_press(&rig, &grant, &frame);
        rig.controller.agent_works(THREAD, false);
        if told {
            rig.controller.talk_began(THREAD, "c1", 0);
        }
        let _ = rig.controller.hear(&*front, THREAD, &said, mic.as_ref());
        rig.fake.uncover("Save");
        let again = rig.click(THREAD, &grant, &frame, "Save");
        assert_eq!(code(&again), "denied", "{way}: {again}");
    }
}

#[test]
fn words_that_race_the_press_or_the_lease_put_down_nothing_of_the_new_one() {
    let typed = json!({ "kind": "final", "source": "typed", "text": ORDER });
    // The person's other message lets the press go while these words are heard, and the agent presses again: that press was refused after they began.
    let (rig, grant, frame) = covered();
    refused_press(&rig, &grant, &frame);
    rig.controller.agent_works(THREAD, false);
    let pressed_again = Mutex::new(None::<Value>);
    let front = |_: &Value| {
        let _ = rig.controller.talked(THREAD);
        *pressed_again.locked() = Some(rig.click(THREAD, &grant, &frame, "Save"));
        says("pass", "not_for_the_screen")
    };
    let _ = rig.controller.hear(&front, THREAD, &typed, None);
    let again = pressed_again.locked().take().expect("the front was asked");
    assert_eq!(code(&again), "failed", "the window was asked once more: {again}");
    rig.fake.uncover("Save");
    assert_eq!(code(&rig.click(THREAD, &grant, &frame, "Save")), "denied", "the newer refusal stands");
    assert_eq!(rig.fake.ops().iter().filter(|op| *op == "act").count(), 2, "nothing was asked of the window after it");
    // The person lends the window anew while these words are heard, and the first press in it is refused: it is another lease's.
    let (rig, grant, frame) = covered();
    refused_press(&rig, &grant, &frame);
    rig.controller.agent_works(THREAD, false);
    let lent = Mutex::new(None::<(Grant, Value, Value)>);
    let front = |_: &Value| {
        let new = rig.grant_for(THREAD, Authority::Do, 600_000);
        let seen = rig.look(THREAD, &new)["frame"].clone();
        let refused = rig.click(THREAD, &new, &seen, "Save");
        *lent.locked() = Some((new, seen, refused));
        says("pass", "not_for_the_screen")
    };
    let _ = rig.controller.hear(&front, THREAD, &typed, None);
    let (new, seen, refused) = lent.locked().take().expect("the front was asked");
    assert_eq!(code(&refused), "failed", "{refused}");
    rig.fake.uncover("Save");
    assert_eq!(code(&rig.click(THREAD, &new, &seen, "Save")), "denied", "the new lease's refusal is not the one that the words came after");
}

#[test]
fn words_to_another_thread_and_a_new_yes_are_told_apart() {
    let (rig, grant, frame) = covered();
    refused_press(&rig, &grant, &frame);
    // What is said to another Thread is no request of this one's agent.
    rig.open("thread-2");
    let other = ears(&rig, "thread-2");
    assert_eq!(other.typed(ORDER), Hearing::Go);
    other.talked();
    assert_eq!(code(&rig.click(THREAD, &grant, &frame, "Save")), "denied");
    // The person lends the window again: that is a new lease, and it has no refusal behind it.
    rig.fake.uncover("Save");
    let again = rig.grant_for(THREAD, Authority::Do, 600_000);
    let seen = rig.look(THREAD, &again);
    let pressed = rig.click(THREAD, &again, &seen["frame"], "Save");
    assert_eq!(pressed["ok"], true, "{pressed}");
    assert_eq!(rig.fake.clicks(), ["Save"]);
}

#[test]
fn a_refusal_that_is_no_press_or_only_says_look_again_holds_nothing() {
    let rig = Rig::new();
    let grant = rig.grant_for(THREAD, Authority::Do, 600_000);
    let frame = rig.look(THREAD, &grant)["frame"].clone();
    // The stand-in window does not focus: the platform refuses, and it is no press.
    let focus = rig.act(THREAD, &grant, &frame, json!({ "role": "button", "name": "Save" }), json!({ "kind": "focus" }));
    assert_eq!((focus["ok"].clone(), code(&focus)), (json!(false), "failed"), "{focus}");
    // The window changed since it was seen: the agent is told to look again, and does.
    rig.fake.change();
    let stale = rig.click(THREAD, &grant, &frame, "Save");
    assert_eq!(code(&stale), "stale", "{stale}");
    let seen = rig.look(THREAD, &grant);
    let pressed = rig.click(THREAD, &grant, &seen["frame"], "Save");
    assert_eq!(pressed["ok"], true, "{pressed}");
    assert_eq!(rig.fake.clicks(), ["Save"]);
}

#[test]
fn the_person_is_not_asked_about_a_step_that_is_held_back_and_is_asked_again_once_they_ask() {
    let (rig, grant, frame) = covered();
    rig.needs_approval_for(&["Delete"]);
    refused_press(&rig, &grant, &frame);
    let held = rig.click(THREAD, &grant, &frame, "Delete");
    assert_eq!(code(&held), "denied", "{held}");
    assert!(rig.question().is_none(), "no question was put to the person for a step that is not made");
    assert_eq!(ears(&rig, THREAD).typed(ORDER), Hearing::Go);
    let asked = rig.click(THREAD, &grant, &frame, "Delete");
    assert_eq!(code(&asked), "needs_approval", "the person's own yes is still asked for: {asked}");
    assert!(rig.question().is_some());
    assert!(rig.fake.clicks().is_empty());
}
