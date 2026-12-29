//! Fake transcripts: what a recognizer writes as a person speaks, and what the keyboard types in its place, played through the voice and the real controller (`hear`) over the fake
//! window. No microphone, no recognizer, no agent and no network: the host is the few lines of `Session`, and everything else is the code of the app.

use super::roundtrip::rig;
use super::*;
use crate::screen::attended;
use crate::screen::attended::rig::Rig;
use std::sync::Arc;
use std::sync::atomic::Ordering;

/// One thing that the recognizer or the keyboard gave.
#[derive(Clone, Copy)]
enum Spoke {
    /// Words that may still change, at a place of the talk.
    Partial(u32, &'static str),
    /// The whole of a talk.
    Final(&'static str),
    /// Words typed where the microphone would have been.
    Typed(&'static str),
}

/// The host of the Thread `t1`: it gives the controller what the person said and what the microphone is at, and the controller does the rest.
struct Session {
    rig: Rig,
    grant: attended::Grant,
    front: Arc<dyn attended::Adapter>,
    /// The opening of the microphone that is listened to now.
    capture: &'static str,
    /// The place of the newest partial that the host has had.
    latest: u32,
    /// How long ago the words were said, when they arrive.
    held_up_ms: u64,
}

impl Session {
    fn new(authority: attended::Authority) -> Session {
        let rig = rig();
        let grant = rig.grant("t1", authority);
        Session { rig, grant, front: Arc::new(handle), capture: "c1", latest: 0, held_up_ms: 0 }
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

    /// The person says or types `spoke`, and the controller takes it from there.
    fn hear(&mut self, spoke: Spoke) -> attended::Heard {
        self.rig.wait(400);
        let said_at = self.rig.now.load(Ordering::SeqCst) - self.held_up_ms;
        let (utterance, mic) = match spoke {
            Spoke::Partial(seq, text) => {
                self.latest = self.latest.max(seq);
                (json!({"kind": "partial", "source": "voice", "text": text, "capture": "c1", "seq": seq, "at_ms": said_at}), true)
            }
            Spoke::Final(text) => (json!({"kind": "final", "source": "voice", "text": text, "capture": "c1", "at_ms": said_at}), true),
            Spoke::Typed(text) => (json!({"kind": "final", "source": "typed", "text": text}), false),
        };
        let mic = mic.then(|| attended::Mic { capture: self.capture.to_string(), latest: self.latest });
        self.rig.controller.hear(&*self.front, "t1", &utterance, mic.as_ref())
    }

    /// The microphone is opened for the person's next talk, and the host tells the controller so: words let go of a hold only if the talk they are of was opened after it began.
    fn opens(&mut self) {
        self.rig.wait(400);
        self.rig.controller.talk_began("t1", self.capture, 0);
    }

    /// What came of each thing in `script`.
    fn play(&mut self, script: &[Spoke]) -> Vec<String> {
        script.iter().map(|spoke| tag(&self.hear(*spoke))).collect()
    }
}

/// What came of words, in one word: the way they went, and for a request whether the controller did it.
fn tag(heard: &attended::Heard) -> String {
    match heard {
        attended::Heard::Pass => "pass".to_string(),
        attended::Heard::Ignore => "ignore".to_string(),
        attended::Heard::Asked { consume, reply } => {
            let done = if reply["ok"] == json!(true) { "ok" } else { reply["code"].as_str().unwrap_or("failed") };
            format!("asked:{}:{done}", if *consume { "only" } else { "also" })
        }
        attended::Heard::Refused { code, .. } => format!("refused:{code}"),
    }
}

#[test]
fn a_spoken_request_to_show_the_error_goes_through_a_look_and_points_with_no_input() {
    let mut session = Session::new(attended::Authority::View);
    // What a recognizer writes as the person speaks: the words grow, and then they are whole. Words that may still change are never acted on.
    assert_eq!(session.play(&[Spoke::Partial(1, "покажи"), Spoke::Partial(2, "покажи ошибку")]), ["ignore", "ignore"]);
    assert!(session.rig.fake.shown().is_empty());
    assert!(!session.held(), "words that are a command in the making hold nothing");

    // The whole of it: the window is looked at first, and then the error that the tree has is pointed at, by its element.
    assert_eq!(tag(&session.hear(Spoke::Final("Покажи ошибку."))), "asked:only:ok");
    assert_eq!(session.rig.fake.shown(), vec!["Error: could not save".to_string()]);
    assert!(session.rig.fake.clicks().is_empty() && session.rig.fake.typed().is_empty(), "pointing made no input");
}

#[test]
fn the_keyboard_does_what_the_microphone_does() {
    let spoken = [Spoke::Final("show the error"), Spoke::Final("show the error"), Spoke::Final("stop")];
    let typed = [Spoke::Typed("show the error"), Spoke::Typed("show the error"), Spoke::Typed("stop")];
    let (mut by_voice, mut by_hand) = (Session::new(attended::Authority::View), Session::new(attended::Authority::View));
    let (a, b) = (by_voice.play(&spoken), by_hand.play(&typed));
    assert_eq!(a, b);
    assert_eq!(a, ["asked:only:ok", "asked:only:ok", "asked:only:ok"]);
    for session in [&by_voice, &by_hand] {
        assert_eq!(session.rig.fake.shown().len(), 2, "the second time needs no look: the tree is the one the first look gave");
        assert_eq!(session.rig.fake.stops(), 1);
        assert_eq!(session.rig.controller.lease_of("t1"), None);
    }
}

#[test]
fn typed_words_have_no_partial_ones_and_a_typed_word_lets_a_held_window_go_on() {
    // Typed words have no partial ones: a window is held back by a person's own hand on it, which is the controller's, and the typed word is for going on.
    let mut session = Session::new(attended::Authority::Do);
    session.rig.controller.signal(attended::Signal::ManualInput);
    assert!(session.held());
    assert_eq!(tag(&session.hear(Spoke::Typed("continue"))), "asked:only:ok");
    assert!(!session.held());
    assert_eq!(session.rig.fake.resumes(), 1);
}

#[test]
fn speaking_over_the_agent_a_clarification_and_a_word_to_go_on() {
    let mut session = Session::new(attended::Authority::Do);
    let looked = session.rig.look("t1", &session.grant);
    assert_eq!(looked["ok"], json!(true), "{looked}");

    // The first sound of the person's talk holds the window back, and the backend drops what it had queued.
    assert_eq!(tag(&session.hear(Spoke::Partial(1, "подожди"))), "pass");
    assert!(session.held());
    assert_eq!(session.rig.fake.pauses(), 1);

    // The talk goes on: it is held already, and nothing is asked a second time.
    assert_eq!(tag(&session.hear(Spoke::Partial(2, "подожди а почему"))), "ignore");
    assert_eq!(session.rig.fake.pauses(), 1);

    // The whole of it is a clarification for the agent: it goes there, and the window stays held back.
    assert_eq!(tag(&session.hear(Spoke::Final("Подожди, а почему ты нажал туда?"))), "pass");
    assert!(session.held());
    assert_eq!(session.rig.fake.pauses(), 1, "held back once");
    let refused = session.rig.click("t1", &session.grant, &looked["frame"], "Save");
    assert_eq!(refused["code"], json!("paused"), "{refused}");

    // Only the person's word lets it go on, and it is the word of a talk that was opened after the hold: words of one that was open when the hold began are older than it.
    session.opens();
    assert_eq!(tag(&session.hear(Spoke::Final("Продолжай"))), "asked:only:ok");
    assert!(!session.held());
    assert_eq!(session.rig.fake.resumes(), 1);
    assert!(session.rig.fake.clicks().is_empty(), "nothing was clicked meanwhile");
}

#[test]
fn partial_words_that_came_late_or_out_of_order_or_from_an_old_opening_change_nothing() {
    let mut session = Session::new(attended::Authority::Do);
    session.latest = 5;
    // An older place of the talk than the newest the host has.
    assert_eq!(tag(&session.hear(Spoke::Partial(4, "подожди"))), "ignore");

    // Words that were said three seconds ago and held up on the way.
    session.latest = 0;
    session.held_up_ms = 3_000;
    assert_eq!(tag(&session.hear(Spoke::Partial(1, "подожди"))), "ignore");

    // The microphone was opened again, and the words of the opening before are gone.
    session.held_up_ms = 0;
    session.capture = "c2";
    assert_eq!(tag(&session.hear(Spoke::Partial(1, "подожди"))), "ignore");
    assert!(!session.held(), "none of them held anything");
    assert_eq!(session.rig.fake.pauses(), 0);

    // The same words, fresh and of the opening that is listened to, do.
    session.capture = "c1";
    assert_eq!(tag(&session.hear(Spoke::Partial(1, "подожди"))), "pass");
    assert!(session.held());
}

#[test]
fn stop_ends_it_all_and_what_is_said_after_goes_to_the_agent() {
    let mut session = Session::new(attended::Authority::Do);
    assert_eq!(tag(&session.hear(Spoke::Final("Стоп"))), "asked:only:ok");
    assert_eq!(session.rig.controller.lease_of("t1"), None);
    assert_eq!(session.rig.fake.stops(), 1);
    // Nothing is lent now: partial words hold nothing, and the other words are the agent's.
    let script = [Spoke::Partial(1, "подожди"), Spoke::Final("покажи ошибку"), Spoke::Final("продолжай"), Spoke::Final("стоп")];
    assert_eq!(session.play(&script), ["ignore", "pass", "pass", "pass"]);
    assert_eq!(session.rig.fake.pauses(), 0);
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
                    // Final-only pointing now cancels outstanding input before a look.
                    // A hold must carry nothing that could approve or retarget that input.
                    if op == "pause" {
                        assert_eq!(host["lease"]["authority"], "do");
                        assert_eq!(host["lease"]["paused"], false);
                        assert_eq!(host["voice"]["working"], true);
                        assert_eq!(*asked, json!({"v": 1, "op": "pause", "thread": host["thread"], "lease": host["lease"]["id"]}));
                        assert!(out.get("approval").is_none() && out.get("authority").is_none());
                        assert_eq!(out["consume"], true);
                        assert!(out.get("next").is_none());
                    } else {
                        assert!(["preview", "show", "stop", "resume"].contains(&op), "{text}: {op}");
                    }
                    assert!(asked.get("action").is_none(), "{text}: a thing to do");
                }
                for yes in ["approved", "approval_given", "granted", "consent"] {
                    assert!(out.get(yes).is_none(), "{text}: {yes}");
                }
            }
        }
    }
}

#[test]
fn ending_a_share_through_call_ears_drops_work_and_cannot_reach_a_sibling() {
    let station = rig();
    let mut ears = attended::Ears::new(station.controller.clone(), Arc::new(handle), "t1");
    let mut other = attended::Ears::new(station.controller.clone(), Arc::new(handle), "t2");
    station.open("t2");
    for (capture, words) in [("alpha", "stop sharing my window"), ("beta", "заверши показ экрана")] {
        station.grant("t1", attended::Authority::Do);
        ears.agent_works(true);
        ears.opened(capture, std::time::Duration::ZERO);
        other.opened(capture, std::time::Duration::ZERO);
        assert!(other.said(capture, words).goes_on());
        assert!(station.controller.lease_of("t1").is_some());
        ears.partial(capture, words);
        assert!(station.controller.lease_of("t1").is_some());
        assert!(matches!(ears.said(capture, words), attended::Hearing::Taken(_)));
        assert!(station.controller.lease_of("t1").is_none());
        let stopped = station.fake.stops();
        assert!(ears.said(capture, words).goes_on());
        assert_eq!(station.fake.stops(), stopped);
        assert!(station.fake.clicks().is_empty() && station.fake.typed().is_empty());
    }
}
