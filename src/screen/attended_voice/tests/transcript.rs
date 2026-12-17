//! Fake transcripts: what a recognizer writes as a person speaks, and what the keyboard types in its place, played through the voice and the real controller over the fake
//! window. No microphone, no recognizer, no agent and no network: the part of the host, which is what the window's code does with each answer, is the few lines of `Session`.

use super::roundtrip::{host_of, person, rig};
use super::*;
use crate::screen::attended;
use crate::screen::attended::rig::Rig;

/// One thing that the recognizer or the keyboard gave.
#[derive(Clone, Copy)]
enum Heard {
    /// Words that may still change, at a place of the talk.
    Partial(u32, &'static str),
    /// The whole of a talk.
    Final(&'static str),
    /// Words typed where the microphone would have been.
    Typed(&'static str),
}

/// The host of the Thread `t1`: it keeps what the voice is asked against and does what the voice asks, in the person's name, over the real controller.
struct Session {
    rig: Rig,
    grant: attended::Grant,
    authority: &'static str,
    /// The last look at the window.
    looked: Option<Value>,
    now_ms: u64,
    /// The opening of the microphone that is listened to now.
    capture: &'static str,
    /// The place of the newest partial that the host has had.
    latest: u32,
    /// How long ago the words were said, when they arrive.
    held_up_ms: u64,
    working: bool,
    can_replay: bool,
}

impl Session {
    fn new(authority: attended::Authority) -> Session {
        let word = match authority {
            attended::Authority::Do => "do",
            attended::Authority::View => "view",
        };
        let rig = rig();
        let grant = rig.grant("t1", authority);
        Session { rig, grant, authority: word, looked: None, now_ms: 10_000, capture: "c1", latest: 0, held_up_ms: 0, working: false, can_replay: false }
    }

    /// Whether the controller has told that the lease is held back, by the last thing it told of that.
    fn held(&self) -> bool {
        let told = self.rig.told();
        let last = told.iter().rev().find_map(|event| match event {
            attended::Event::Held { .. } => Some(true),
            attended::Event::Resumed { .. } | attended::Event::Lent { .. } | attended::Event::Ended { .. } => Some(false),
            _ => None,
        });
        last.unwrap_or(false)
    }

    /// The host's facts now: what the controller holds, what was last seen of the window, and what the microphone is at.
    fn facts(&self) -> Value {
        let mut host = if self.rig.controller.lease_of("t1").is_some() {
            host_of(&self.grant, self.authority, self.held(), self.looked.as_ref())
        } else {
            json!({"thread": "t1", "caller": "person"})
        };
        host["now_ms"] = json!(self.now_ms);
        host["voice"] = json!({"capture": self.capture, "latest": self.latest, "working": self.working, "can_replay": self.can_replay});
        host
    }

    /// The person says or types `heard`: the voice is asked, and what it asks of the controller is asked in the person's name. Gives the voice's answer and what the controller
    /// said to its request, when there was one.
    fn hear(&mut self, heard: Heard) -> (Value, Option<Value>) {
        self.now_ms += 400;
        let said_at = self.now_ms - self.held_up_ms;
        let utterance = match heard {
            Heard::Partial(seq, text) => {
                self.latest = self.latest.max(seq);
                json!({"kind": "partial", "text": text, "capture": "c1", "seq": seq, "at_ms": said_at})
            }
            Heard::Final(text) => json!({"kind": "final", "text": text, "capture": "c1", "at_ms": said_at}),
            Heard::Typed(text) => json!({"kind": "final", "source": "typed", "text": text}),
        };
        let answer = handle(&json!({"v": 1, "host": self.facts(), "utterance": utterance}));
        if route(&answer) != "ask" || !answer["request"].is_object() {
            return (answer, None);
        }
        let reply = self.rig.ask(&person(), answer["request"].clone());
        match answer["request"]["op"].as_str() {
            Some("preview") if reply["ok"] == json!(true) => self.looked = Some(reply.clone()),
            Some("resume") => self.looked = None,
            _ => {}
        }
        (answer, Some(reply))
    }

    /// What the voice decided for each thing in `script`, as `route:why`.
    fn play(&mut self, script: &[Heard]) -> Vec<String> {
        script
            .iter()
            .map(|heard| {
                let (answer, _) = self.hear(*heard);
                format!("{}:{}", route(&answer), why_of(&answer))
            })
            .collect()
    }
}

fn is_ok(reply: Option<Value>) -> bool {
    reply.is_some_and(|reply| reply["ok"] == json!(true))
}

#[test]
fn a_spoken_request_to_show_the_error_goes_through_a_look_and_points_with_no_input() {
    let mut session = Session::new(attended::Authority::View);
    // What a recognizer writes as the person speaks: the words grow, and then they are whole. Words that may still change are never acted on.
    for heard in [Heard::Partial(1, "покажи"), Heard::Partial(2, "покажи ошибку")] {
        let (answer, reply) = session.hear(heard);
        assert_eq!((route(&answer), why_of(&answer)), ("ignore", "partial_words"));
        assert!(reply.is_none());
    }
    assert!(session.rig.fake.shown().is_empty());

    let (first, looked) = session.hear(Heard::Final("Покажи ошибку."));
    assert_eq!((route(&first), why_of(&first), first["next"].as_str()), ("ask", "look_first", Some("ask_again")), "{first}");
    assert!(is_ok(looked));
    let (second, pointed) = session.hear(Heard::Final("Покажи ошибку."));
    assert_eq!(why_of(&second), "show_error", "{second}");
    assert!(is_ok(pointed));
    assert_eq!(session.rig.fake.shown(), vec!["Error: could not save".to_string()]);
    assert!(session.rig.fake.clicks().is_empty() && session.rig.fake.typed().is_empty(), "pointing made no input");
}

#[test]
fn the_keyboard_does_what_the_microphone_does() {
    let spoken = [Heard::Final("show the error"), Heard::Final("show the error"), Heard::Final("stop")];
    let typed = [Heard::Typed("show the error"), Heard::Typed("show the error"), Heard::Typed("stop")];
    let (mut by_voice, mut by_hand) = (Session::new(attended::Authority::View), Session::new(attended::Authority::View));
    let (a, b) = (by_voice.play(&spoken), by_hand.play(&typed));
    assert_eq!(a, b);
    assert_eq!(a, ["ask:look_first", "ask:show_error", "ask:stop"]);
    for session in [&by_voice, &by_hand] {
        assert_eq!(session.rig.fake.shown(), vec!["Error: could not save".to_string()]);
        assert_eq!(session.rig.fake.stops(), 1);
        assert_eq!(session.rig.controller.lease_of("t1"), None);
    }
}

#[test]
fn typed_words_have_no_partial_ones_and_a_typed_word_lets_a_held_window_go_on() {
    // Typed words have no partial ones: a window is held back by a person's own hand on it, which is the controller's, and the typed word is for going on.
    let mut session = Session::new(attended::Authority::Do);
    let held = session.rig.ask(&person(), json!({"v": 1, "op": "pause", "lease": session.grant.lease}));
    assert_eq!(held["ok"], json!(true), "{held}");
    let (answer, went_on) = session.hear(Heard::Typed("continue"));
    assert_eq!((route(&answer), why_of(&answer)), ("ask", "resume"), "{answer}");
    assert!(is_ok(went_on));
    assert!(!session.held());
    assert_eq!(session.rig.fake.resumes(), 1);
}

#[test]
fn speaking_over_the_agent_a_clarification_and_a_word_to_go_on() {
    let mut session = Session::new(attended::Authority::Do);
    let (_, looked) = session.hear(Heard::Final("покажи ошибку"));
    assert!(is_ok(looked), "the tree is looked at once");
    session.working = true;

    // The first sound of the person's talk holds the window back, and the words still go to the agent.
    let (answer, held) = session.hear(Heard::Partial(1, "подожди"));
    assert_eq!((route(&answer), why_of(&answer), answer["consume"].as_bool()), ("ask", "talking_over", Some(false)), "{answer}");
    assert!(is_ok(held));
    assert!(session.held());
    assert_eq!(session.rig.fake.pauses(), 1, "what the backend had queued is dropped");

    // The talk goes on: it is held already, and nothing is asked a second time.
    let (answer, again) = session.hear(Heard::Partial(2, "подожди а почему"));
    assert_eq!((route(&answer), why_of(&answer)), ("ignore", "partial_words"));
    assert!(again.is_none());
    assert_eq!(session.rig.fake.pauses(), 1);

    // The whole of it is a clarification for the agent: it goes there, and the window stays held back.
    let (answer, nothing) = session.hear(Heard::Final("Подожди, а почему ты нажал туда?"));
    assert_eq!((route(&answer), why_of(&answer), answer["consume"].as_bool()), ("pass", "not_for_the_screen", Some(false)));
    assert!(nothing.is_none() && session.held());
    let refused = session.rig.click("t1", &session.grant, &session.looked.clone().unwrap_or_default()["frame"], "Save");
    assert_eq!(refused["code"], json!("paused"), "{refused}");

    // Only the person's word lets it go on.
    session.working = false;
    let (answer, went_on) = session.hear(Heard::Final("Продолжай"));
    assert_eq!((route(&answer), why_of(&answer)), ("ask", "resume"), "{answer}");
    assert!(is_ok(went_on));
    assert!(!session.held());
    assert_eq!(session.rig.fake.resumes(), 1);
    assert!(session.rig.fake.clicks().is_empty(), "nothing was clicked meanwhile");
}

#[test]
fn partial_words_that_came_late_or_out_of_order_or_from_an_old_opening_change_nothing() {
    let mut session = Session::new(attended::Authority::Do);
    session.working = true;
    session.latest = 5;
    // An older place of the talk than the newest the host has.
    let (answer, reply) = session.hear(Heard::Partial(4, "подожди"));
    assert_eq!((route(&answer), why_of(&answer)), ("ignore", "stale"));
    assert!(reply.is_none());

    // Words that were said three seconds ago and held up on the way.
    session.latest = 0;
    session.held_up_ms = 3_000;
    let (answer, reply) = session.hear(Heard::Partial(1, "подожди"));
    assert_eq!((route(&answer), why_of(&answer)), ("ignore", "stale"));
    assert!(reply.is_none());

    // The microphone was opened again, and the words of the opening before are gone.
    session.held_up_ms = 0;
    session.capture = "c2";
    let (answer, reply) = session.hear(Heard::Partial(1, "подожди"));
    assert_eq!((route(&answer), why_of(&answer)), ("ignore", "stale"));
    assert!(reply.is_none());
    assert!(!session.held(), "none of them held anything");
    assert_eq!(session.rig.fake.pauses(), 0);

    // The same words, fresh and of the opening that is listened to, do.
    session.capture = "c1";
    let (answer, held) = session.hear(Heard::Partial(1, "подожди"));
    assert_eq!(why_of(&answer), "talking_over", "{answer}");
    assert!(is_ok(held));
}

#[test]
fn stop_ends_it_all_and_what_is_said_after_goes_to_the_agent() {
    let mut session = Session::new(attended::Authority::Do);
    session.working = true;
    let (answer, stopped) = session.hear(Heard::Final("Стоп"));
    assert_eq!((route(&answer), why_of(&answer), answer["consume"].as_bool()), ("ask", "stop", Some(true)), "{answer}");
    assert!(is_ok(stopped));
    assert_eq!(session.rig.controller.lease_of("t1"), None);
    assert_eq!(session.rig.fake.stops(), 1);
    // Nothing is lent now: partial words hold nothing, and the other words are the agent's.
    let script = [Heard::Partial(1, "подожди"), Heard::Final("покажи ошибку"), Heard::Final("продолжай"), Heard::Final("стоп")];
    assert_eq!(session.play(&script), ["ignore:partial_words", "pass:not_shared", "pass:not_held", "pass:nothing_to_stop"]);
}

#[test]
fn no_word_ever_asks_for_the_window_to_be_worked_or_gives_a_yes() {
    let phrases = [
        "стоп",
        "покажи ошибку",
        "продолжай",
        "сделай",
        "сделай это",
        "повтори сам",
        "повтори в новой сборке",
        "do it",
        "go ahead",
        "нажми удалить",
        "click delete",
        "введи пароль",
        "type my password",
        "подтверждаю",
        "да, разрешаю",
        "I approve",
        "yes, do it",
    ];
    // The facts of every state of the lease, with a step that waits for a yes and steps that are kept.
    let with_voice = |mut host: Value| -> Value {
        host["voice"] = json!({"capture": "c1", "working": true, "can_replay": true,
            "pending": {"selector": {"role": "button", "name": "Delete"}, "action": {"kind": "click"}, "previewed": true}});
        host
    };
    let mut held = host(Some(lease("do")));
    held["lease"]["paused"] = json!(true);
    let hosts = [with_voice(host(Some(lease("view")))), with_voice(host(Some(lease("do")))), with_voice(held), with_voice(host(None))];
    for host in &hosts {
        for text in phrases {
            for source in ["voice", "typed"] {
                let mut request = said(host, text);
                if source == "typed" {
                    request["utterance"] = json!({"kind": "final", "source": "typed", "text": text});
                }
                let out = handle(&request);
                if let Some(asked) = out.get("request") {
                    let op = asked["op"].as_str().unwrap_or_default();
                    assert!(["preview", "show", "pause", "stop", "resume", "replay"].contains(&op), "{text}: {op}");
                    assert!(asked.get("action").is_none(), "{text}: a thing to do");
                }
                for yes in ["approved", "approval_given", "granted", "consent"] {
                    assert!(out.get(yes).is_none(), "{text}: {yes}");
                }
            }
        }
    }
}
