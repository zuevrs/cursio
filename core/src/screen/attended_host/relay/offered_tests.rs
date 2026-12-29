//! The pictures that the controller offers while a call is served are noted for that call alone, and an answer that was never written gives them back to the yes (`offered`). The notes are
//! proved over stand-in cores; the give-back over the real adapter, the door and the controller, joined as the host joins them, over a fake window. No window, agent or screen is real.

use super::offered::{Noting, refuse, watching};
use crate::screen::attended::fake::Fake;
use crate::screen::attended::rig::Rig;
use crate::screen::attended::{Authority, Cause, Door, Receipt, Scope};
use crate::screen::attended_agent::mcp::{self, Host};
use crate::screen::attended_agent::{Attended, Core, Origin, Through};
use crate::screen::attended_host::tests::THREAD;
use crate::unpoisoned::Locked as _;
use serde_json::{Value, json};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};

/// What was said to a core of a picture: for which Thread, under which id, and what.
type Word = (String, String, Receipt);

/// A core that offers a picture under the id that the request names, and keeps each word that is said of one.
struct Offering {
    words: Arc<Mutex<Vec<Word>>>,
}

impl Core for Offering {
    fn ask(&self, request: &Value) -> Value {
        match request["offer"].as_str() {
            Some(id) => json!({ "ok": true, "evidence": { "receipt": id } }),
            None => json!({ "ok": true }),
        }
    }

    fn receipt(&self, thread: &str, id: &str, said: Receipt) {
        self.words.locked().push((thread.to_string(), id.to_string(), said));
    }
}

fn offering() -> (Noting<Offering>, Arc<Mutex<Vec<Word>>>) {
    let words = Arc::new(Mutex::new(Vec::new()));
    (Noting(Offering { words: words.clone() }), words)
}

#[test]
fn the_ids_of_the_pictures_that_a_core_offers_are_noted_for_the_call_that_is_watched_and_for_no_other() {
    let (core, _) = offering();
    let offer = |id: &str| json!({ "offer": id });

    // Nothing is watched: nothing is kept for a call that comes later.
    core.ask(&offer("p0"));
    let (_, ids) = watching(|| core.ask(&json!({})));
    assert!(ids.is_empty(), "what was offered before a call was watched is of no call: {ids:?}");

    // A call that is watched is given the id of each picture offered for it, in order; an answer that offers none adds none, and the answer is as the core made it.
    let (answer, ids) = watching(|| {
        core.ask(&json!({}));
        core.ask(&offer("p1"));
        core.ask(&offer("p2"))
    });
    assert_eq!(ids, ["p1", "p2"]);
    assert_eq!(answer["evidence"]["receipt"], "p2", "noting leaves the answer as it was: {answer}");

    // Once: the next call starts with none, and what is asked after a call was served is noted for none.
    core.ask(&offer("p3"));
    let (_, ids) = watching(|| ());
    assert!(ids.is_empty(), "{ids:?}");
}

#[test]
fn the_word_on_a_picture_goes_on_to_the_core_that_noting_wraps() {
    let (core, words) = offering();
    core.receipt(THREAD, "p1", Receipt::Refused(Cause::Stale));
    assert_eq!(*words.locked(), [(THREAD.to_string(), "p1".to_string(), Receipt::Refused(Cause::Stale))]);
}

/// What an agent that takes pictures says at its start.
fn takes_pictures() -> Value {
    json!({
        "protocolVersion": 1,
        "agentCapabilities": { "promptCapabilities": { "image": true }, "mcpCapabilities": { "http": true, "sse": false } },
        "_meta": { "steering": { "supported": true } },
    })
}

/// A synthetic display, and a tiny synthetic picture of it that the backend says it hid what is protected in.
fn the_display() -> Fake {
    Fake::new("Fixture").with_tree(json!({ "role": "display", "name": "Screen 1" })).with_picture(8).with_masked()
}

/// The bound that the agent names for a picture.
fn allowed() -> Value {
    json!({ "max_side": 512, "max_bytes": 100_000 })
}

/// The answer that is in the text of a result of the tool.
fn said(result: &Value) -> Value {
    serde_json::from_str(result["content"][0]["text"].as_str().expect("the answer is text")).expect("the text is JSON")
}

/// The adapter, the door and the controller one over the other as the host joins them (the core is `Noting` over `Through`), over a fake window: the person lent a whole display, to be looked at,
/// for ten minutes.
struct Joined {
    attended: Arc<Attended>,
    rig: Rig,
    host: Host,
}

impl Joined {
    fn new() -> Joined {
        let rig = Rig::over(the_display());
        rig.open(THREAD);
        let grant = rig.controller.grant(THREAD, "w1", Scope::Display, Authority::View, 600_000).expect("the person's yes is taken");
        let door = Arc::new(Door::new(rig.controller.clone()));
        door.bind(THREAD, true);
        let attended = Arc::new(Attended::new());
        attended.connect(Noting(Through(door)));
        assert!(attended.bind(THREAD, "codex", &takes_pictures(), Origin::Person).is_ok());
        // The host names no window for a lease of the display.
        let host = Host { thread: THREAD.into(), lease: grant.lease, window: None, generation: grant.generation };
        Joined { attended, rig, host }
    }

    /// What the agent says, as the tool takes it for the display, and what it is answered with, whole: the text and, after it, a picture where one was given.
    fn whole(&self, mut arguments: Value) -> Value {
        arguments["scope"] = json!("display");
        mcp::call_with(&self.attended, &self.host, &arguments)
    }

    /// The agent looks, and is given the frame of what it looked at.
    fn looks(&self) -> Value {
        said(&self.whole(json!({ "op": "preview" })))["tree"]["frame"].clone()
    }

    /// What the yes has had of its pictures: those that count, and those that were given back.
    fn counted(&self) -> (u32, u32) {
        let stats = self.rig.controller.stats(THREAD);
        (stats.images, stats.images_given_back)
    }
}

#[test]
fn a_picture_in_an_answer_that_was_never_written_is_given_back_and_its_screen_is_pictured_again_while_one_that_was_written_stays_counted() {
    let joined = Joined::new();
    let frame = joined.looks();

    // The call is served as the relay serves it, and the program that asked is gone before the answer can be written.
    let (given, pictures) = watching(|| joined.whole(json!({ "op": "preview", "frame": frame, "image": allowed() })));
    assert_eq!(given["content"][1]["type"], "image", "{given}");
    assert_eq!(pictures.len(), 1, "the controller offered one picture for the call: {pictures:?}");
    assert!(!given.to_string().contains(&pictures[0]), "the id is the host's: nothing that the agent is given says it: {given}");
    assert_eq!(joined.counted(), (1, 0), "counted as it was offered");

    refuse(&joined.rig.controller, THREAD, &pictures);
    assert_eq!(joined.counted(), (0, 1), "it was never given: it is given back to the yes");

    // The first word on a picture is the only one, and a word of another Thread is nothing.
    refuse(&joined.rig.controller, THREAD, &pictures);
    refuse(&joined.rig.controller, "thread-2", &pictures);
    assert_eq!(joined.counted(), (0, 1));

    // The agent looks again and asks again, and the picture of the screen is given: the window was asked for a look and a picture, and no step was made. This answer is written, and nobody says
    // a word of its picture, so it stays counted.
    let frame = joined.looks();
    let (again, pictures) = watching(|| joined.whole(json!({ "op": "preview", "frame": frame, "image": allowed() })));
    assert_eq!(again["content"][1]["type"], "image", "{again}");
    assert_eq!(pictures.len(), 1);
    assert_eq!(joined.counted(), (1, 1), "the picture that was written is counted, and the one that was given back is not");
    assert!(joined.rig.fake.ops().iter().all(|op| op == "preview"), "nothing was asked of the window but looks: {:?}", joined.rig.fake.ops());
}

#[test]
fn a_picture_that_the_adapter_did_not_hand_over_was_said_so_already_and_the_relay_gives_nothing_back_twice() {
    let joined = Joined::new();
    let frame = joined.looks();

    // The agent of the Thread is switched while the window makes the picture: it is the picture of the one that asked, the one that has the Thread now is not given it, and the adapter says so to
    // the controller at once.
    let (attended, switching) = (Arc::downgrade(&joined.attended), Arc::new(AtomicBool::new(true)));
    joined.rig.fake.after("preview", move || {
        if switching.swap(false, Ordering::SeqCst)
            && let Some(attended) = attended.upgrade()
        {
            assert!(attended.bind(THREAD, "claude", &takes_pictures(), Origin::Person).is_ok());
        }
    });
    let (refused, pictures) = watching(|| joined.whole(json!({ "op": "preview", "frame": frame, "image": allowed() })));
    assert_eq!(refused["content"].as_array().map(Vec::len), Some(1), "no picture went to the one that did not ask: {refused}");
    assert_eq!(pictures.len(), 1, "the controller offered it all the same, and the relay knows its id");
    assert_eq!(joined.counted(), (0, 1), "the adapter's own word gave it back");

    // The relay's word comes second: if the answer that refuses is not written either, the picture is not given back twice.
    refuse(&joined.rig.controller, THREAD, &pictures);
    assert_eq!(joined.counted(), (0, 1));
}
