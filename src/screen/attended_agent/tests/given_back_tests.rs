//! A picture that the core counted as offered and that the adapter did not hand over is said so to the core, with the reason (`Core::receipt`), at every way out of the ask; one that was handed over is
//! said nothing of; and the id that the core gave the picture is the host's and is never in what an agent is told, nor a word that an agent can say. The core here is the desk, with an id for each picture
//! that it hands back as the controller gives one; what the controller does with a word (gives the picture back to the yes once, and only for the lease and the Thread that it was offered to) is
//! `attended/picture_receipt_tests.rs`. The last two tests put the adapter, the door and the real controller one over the other as the host joins them, over a fake window: the word reaches the
//! controller, and the screen is pictured again. No window, agent or screen is real.

use super::super::mcp::{self, Host};
use super::super::{Attended, Core, Origin, Through};
use super::kit::{Desk, GENERATION, LEASE, THREAD, WINDOW, held, initialize, said, small_picture};
use crate::screen::attended::fake::Fake;
use crate::screen::attended::rig::Rig;
use crate::screen::attended::{Authority, Cause, Door, Receipt, Scope};
use serde_json::{Value, json};
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex, Weak};

/// What was said to the core of a picture: for which Thread, under which id, and what.
type Word = (String, String, Receipt);

/// The desk as a core that gives each picture that it hands back an id, as the controller does, and keeps each word that is said of one. Where `instead` is, that is what the core says to an ask for a
/// picture; `before_the_answer` is done as the core answers such an ask, which is how a Thread changes while a picture is made.
struct Heard {
    inner: Box<dyn Core>,
    words: Arc<Mutex<Vec<Word>>>,
    offers: AtomicUsize,
    instead: Option<Value>,
    before_the_answer: Box<dyn Fn() + Send + Sync>,
}

impl Core for Heard {
    fn ask(&self, request: &Value) -> Value {
        let mut answer = self.inner.ask(request);
        if !request.get("image").is_some_and(Value::is_object) {
            return answer;
        }
        (self.before_the_answer)();
        if let Some(instead) = &self.instead {
            return instead.clone();
        }
        if answer["ok"] == true {
            let id = format!("picture-{}", self.offers.fetch_add(1, Ordering::SeqCst) + 1);
            answer["evidence"]["receipt"] = json!(id);
        }
        answer
    }

    fn receipt(&self, thread: &str, id: &str, said: Receipt) {
        held(&self.words).push((thread.to_string(), id.to_string(), said));
    }
}

fn host() -> Host {
    Host { thread: THREAD.into(), lease: LEASE.into(), window: Some(WINDOW.into()), generation: GENERATION.into() }
}

/// A Thread bound as Codex, whose agent takes pictures, over a `Heard` core: what it was told of the pictures, and `then` done to the adapter the first time that a picture is asked of the core.
fn bound_with(instead: Option<Value>, then: impl Fn(&Attended) + Send + Sync + 'static) -> (Arc<Attended>, Arc<Desk>, Arc<Mutex<Vec<Word>>>) {
    let desk = Desk::new();
    let words = Arc::new(Mutex::new(Vec::new()));
    let attended = Arc::new(Attended::new());
    let weak: Weak<Attended> = Arc::downgrade(&attended);
    let once = AtomicBool::new(false);
    let core = Heard {
        inner: Box::new(desk.core()),
        words: Arc::clone(&words),
        offers: AtomicUsize::new(0),
        instead,
        before_the_answer: Box::new(move || {
            if !once.swap(true, Ordering::SeqCst)
                && let Some(attended) = weak.upgrade()
            {
                then(&*attended);
            }
        }),
    };
    attended.connect(core);
    assert!(attended.bind(THREAD, "codex", &initialize(true), Origin::Person).is_ok());
    (attended, desk, words)
}

fn bound() -> (Arc<Attended>, Arc<Desk>, Arc<Mutex<Vec<Word>>>) {
    bound_with(None, |_| {})
}

/// What the agent is told of a call, and whether it failed.
fn told(attended: &Attended, arguments: Value) -> (Value, bool) {
    said(&mcp::call_with(attended, &host(), &arguments))
}

/// The frame of what the Thread looked at.
fn looked(attended: &Attended) -> String {
    let (answer, failed) = told(attended, json!({ "op": "preview" }));
    assert!(!failed, "{answer}");
    answer["tree"]["frame"].as_str().unwrap_or("").to_string()
}

fn picture_of(frame: &str, ask: Value) -> Value {
    json!({ "op": "preview", "frame": frame, "image": ask })
}

fn words_of(words: &Arc<Mutex<Vec<Word>>>) -> Vec<Word> {
    held(words).clone()
}

/// The word that is said of the `n`th picture that the core offered, for the Thread that asked.
fn refused_as(n: usize, cause: Cause) -> Word {
    (THREAD.to_string(), format!("picture-{n}"), Receipt::Refused(cause))
}

/// A picture that was not given: the agent is told that it failed, and with what code.
fn not_given(attended: &Attended, arguments: Value, code: &str) -> Value {
    let (answer, failed) = told(attended, arguments);
    assert!(failed && answer["ok"] == false, "{answer}");
    assert_eq!(answer["evidence"]["code"], code, "{answer}");
    assert!(answer["evidence"].get("image").is_none() && answer["evidence"].get("receipt").is_none(), "{answer}");
    answer
}

#[test]
fn a_picture_that_is_handed_over_is_said_nothing_of_and_its_id_is_not_told_to_the_agent() {
    let (attended, _, words) = bound();
    let frame = looked(&attended);
    let (answer, failed) = told(&attended, picture_of(&frame, json!({})));
    assert!(!failed && answer["ok"] == true, "{answer}");
    assert_eq!(answer["evidence"]["image"]["mime"], "image/png", "{answer}");
    assert!(answer["evidence"].get("receipt").is_none(), "the id is the host's to answer the core with, and is no word of the agent's: {answer}");
    assert!(words_of(&words).is_empty(), "a picture that was handed over is not said to be taken here: one that nobody answers for stays counted");
}

#[test]
fn a_picture_that_is_not_to_be_given_is_said_not_to_have_been_taken_and_why() {
    let (attended, desk, words) = bound();
    let frame = looked(&attended);
    let asked_for = json!({ "max_side": 512, "max_bytes": 100 });
    let cases = [
        (json!({ "mime": "image/svg+xml", "width": 8, "height": 8, "data": "iVBORw0KGgo=" }), Cause::Unsupported, "a kind that goes on to nobody"),
        (json!({ "mime": "image/png", "width": 4_000, "height": 8, "data": "iVBORw0KGgo=" }), Cause::Oversized, "wider than the side that was allowed"),
        (json!({ "mime": "image/png", "width": 8, "height": 8, "data": "A".repeat(400) }), Cause::Oversized, "heavier than the bytes that were asked for"),
        (json!({ "mime": "image/png", "width": 8, "height": 8, "data": "not base64!" }), Cause::Other, "no base64"),
        (json!({ "mime": "image/png", "width": 8, "height": 8 }), Cause::Other, "no data"),
        (json!("a picture"), Cause::Other, "no picture at all"),
    ];
    let count = cases.len();
    for (n, (image, cause, why)) in cases.into_iter().enumerate() {
        *held(&desk.picture) = image;
        not_given(&attended, picture_of(&frame, asked_for.clone()), "bad_image");
        assert_eq!(words_of(&words).last(), Some(&refused_as(n + 1, cause)), "{why}");
    }
    assert_eq!(words_of(&words).len(), count, "one word for each picture that was offered, and none for the look");

    // A frame with something protected in it, and a desk that does not say that it hid it.
    *held(&desk.picture) = small_picture();
    desk.hides.store(false, Ordering::SeqCst);
    not_given(&attended, picture_of(&frame, json!({ "max_side": 512, "max_bytes": 100_000 })), "protected_in_view");
    assert_eq!(words_of(&words).last(), Some(&refused_as(count + 1, Cause::Unmasked)));

    // Safe retry: the desk says that it hid what is protected, and the picture is given. Nothing is said of it, and the earlier words stand.
    desk.hides.store(true, Ordering::SeqCst);
    let (given, failed) = told(&attended, picture_of(&frame, json!({ "max_side": 512, "max_bytes": 100_000 })));
    assert!(!failed && given["ok"] == true, "{given}");
    assert_eq!(words_of(&words).len(), count + 1, "{given}");
}

#[test]
fn a_core_that_refuses_an_ask_for_a_picture_that_it_numbered_is_said_not_to_have_been_taken_and_nothing_else_of_it_is_said() {
    let instead = json!({ "ok": false, "reason": "the window refused", "evidence": { "receipt": "picture-7", "code": "failed" } });
    let (attended, desk, words) = bound_with(Some(instead), |_| {});
    let frame = looked(&attended);
    let answer = not_given(&attended, picture_of(&frame, json!({})), "failed");
    assert_eq!(answer["reason"], "the window refused");
    assert_eq!(words_of(&words), [(THREAD.to_string(), "picture-7".to_string(), Receipt::Refused(Cause::Other))]);
    assert_eq!(desk.asked("preview").len(), 2, "the look, and the ask that the core refused");

    // A refusal that the adapter makes before it asks the core is no picture that was offered: nothing was counted, and nothing is said.
    let (attended, _, words) = bound();
    let _ = looked(&attended);
    not_given(&attended, picture_of("frame-9", json!({})), "look_first");
    not_given(&attended, json!({ "op": "preview", "image": {} }), "look_first");
    assert!(words_of(&words).is_empty());
}

#[test]
fn a_picture_that_was_made_for_a_thread_that_is_not_the_one_that_asked_any_more_is_said_not_to_have_been_taken() {
    // The Thread ended while the picture was made.
    let (attended, _, words) = bound_with(None, |attended| attended.unbind(THREAD));
    let frame = looked(&attended);
    not_given(&attended, picture_of(&frame, json!({})), "stale_recipient");
    assert_eq!(words_of(&words), [refused_as(1, Cause::Recipient)], "an agent that was let go of is another recipient than the one that asked");

    // Its agent was switched: another binding, and so another recipient, though it has the same word.
    let (attended, _, words) = bound_with(None, |attended| {
        assert!(attended.bind(THREAD, "claude", &initialize(true), Origin::Person).is_ok());
    });
    let frame = looked(&attended);
    not_given(&attended, picture_of(&frame, json!({})), "stale_recipient");
    assert_eq!(words_of(&words), [refused_as(1, Cause::Recipient)]);
    // Safe retry for the new binding: it looks, and the picture that it asks for is given, and said nothing of.
    let frame = looked(&attended);
    let (given, failed) = told(&attended, picture_of(&frame, json!({})));
    assert!(!failed && given["ok"] == true, "{given}");
    assert_eq!(words_of(&words).len(), 1, "{given}");

    // The window was paused: what was looked at is not trusted, and the frame is not the one that is held.
    let (attended, _, words) = bound_with(None, |attended| {
        let paused = told(attended, json!({ "op": "pause" }));
        assert!(!paused.1, "{}", paused.0);
    });
    let frame = looked(&attended);
    not_given(&attended, picture_of(&frame, json!({})), "stale_recipient");
    assert_eq!(words_of(&words), [refused_as(1, Cause::Stale)]);
}

#[test]
fn what_an_agent_says_is_never_a_word_on_a_picture() {
    let (attended, desk, words) = bound();
    let frame = looked(&attended);
    let offered = json!({ "op": "preview", "frame": frame, "image": {}, "receipt": "picture-1" });
    not_given(&attended, offered, "unknown_key");
    let inside = json!({ "op": "preview", "frame": frame, "image": { "receipt": "picture-1" } });
    not_given(&attended, inside, "unknown_key");
    let as_an_op = json!({ "op": "receipt", "id": "picture-1" });
    let (answer, failed) = told(&attended, as_an_op);
    assert!(failed && answer["ok"] == false, "{answer}");
    assert!(words_of(&words).is_empty(), "no word of an agent's reached the core");
    assert_eq!(desk.asked("preview").len(), 1, "and none of its asks did: only the look was made");
}

/// A synthetic display, and a tiny synthetic picture of it that the backend says it hid what is protected in.
fn the_display() -> Fake {
    Fake::new("Fixture").with_tree(json!({ "role": "display", "name": "Screen 1" })).with_picture(8).with_masked()
}

/// The bound that the agent names for a picture.
fn allowed() -> Value {
    json!({ "max_side": 512, "max_bytes": 100_000 })
}

fn code(said: &Value) -> &str {
    said["evidence"]["code"].as_str().unwrap_or("none")
}

/// The adapter, the door and the controller one over the other as the host joins them (`Through`), over a fake window: the person lent a whole display, to be looked at, for ten minutes.
struct Chain {
    attended: Arc<Attended>,
    rig: Rig,
    host: Host,
}

impl Chain {
    fn of(fake: Fake) -> Chain {
        let rig = Rig::over(fake);
        rig.open(THREAD);
        let grant = rig.controller.grant(THREAD, "w1", Scope::Display, Authority::View, 600_000).expect("the person's yes is taken");
        let door = Arc::new(Door::new(rig.controller.clone()));
        door.bind(THREAD, true);
        let attended = Arc::new(Attended::new());
        attended.connect(Through(door));
        assert!(attended.bind(THREAD, "codex", &initialize(true), Origin::Person).is_ok());
        // The host names no window for a lease of the display.
        let host = Host { thread: THREAD.into(), lease: grant.lease, window: None, generation: grant.generation };
        Chain { attended, rig, host }
    }

    /// What the agent says, as the tool takes it, and what it is answered with, whole: the text and, after it, a picture where one was given. A display is asked for by saying so.
    fn whole(&self, mut arguments: Value) -> Value {
        arguments["scope"] = json!("display");
        mcp::call_with(&self.attended, &self.host, &arguments)
    }

    fn preview_frame(&self) -> String {
        let reply = self.says(json!({ "op": "preview" }));
        assert_eq!(reply["ok"], true, "{reply}");
        assert_eq!(reply["tree"]["scope"], "display", "{reply}");
        let details = &reply["evidence"]["window"];
        assert!(details["app"].is_string() && details["title"].is_string(), "{reply}");
        assert!(details.get("pid").is_none() && details.get("bundle").is_none(), "{reply}");
        reply["tree"]["frame"].as_str().unwrap_or_else(|| panic!("{reply}")).to_owned()
    }

    /// The same, as the answer that is in the text of the result.
    fn says(&self, arguments: Value) -> Value {
        said(&self.whole(arguments)).0
    }
}

#[test]
fn a_picture_that_was_handed_over_stays_counted_through_the_door_and_its_screen_is_not_pictured_twice() {
    let chain = Chain::of(the_display());
    let frame = chain.preview_frame();
    let given = chain.whole(json!({ "op": "preview", "frame": frame, "image": allowed() }));
    assert_eq!(given["content"][1]["type"], "image", "{given}");
    let again = chain.says(json!({ "op": "preview", "frame": frame, "image": allowed() }));
    assert_eq!((again["ok"].clone(), code(&again)), (json!(false), "budget"), "{again}");
    let stats = chain.rig.controller.stats(THREAD);
    assert_eq!((stats.images, stats.images_given_back), (1, 0), "no word was said of the picture that was given, and it stayed counted");
}

#[test]
fn a_picture_that_the_controller_offered_and_the_adapter_did_not_hand_over_is_given_back_and_its_screen_is_pictured_again() {
    let chain = Chain::of(the_display());
    let frame = chain.preview_frame();
    // The agent of the Thread is switched while the window makes the picture: it is the picture of the one that asked, and the one that has the Thread now is not given it.
    let switching = Arc::new(AtomicBool::new(false));
    let (attended, switch) = (Arc::downgrade(&chain.attended), Arc::clone(&switching));
    chain.rig.fake.after("preview", move || {
        if switch.swap(false, Ordering::SeqCst)
            && let Some(attended) = attended.upgrade()
        {
            assert!(attended.bind(THREAD, "claude", &initialize(true), Origin::Person).is_ok());
        }
    });
    switching.store(true, Ordering::SeqCst);
    let refused = chain.whole(json!({ "op": "preview", "frame": frame, "image": allowed() }));
    assert_eq!(refused["content"].as_array().map(Vec::len), Some(1), "no picture went to the one that did not ask: {refused}");
    let (words, failed) = said(&refused);
    assert!(failed && code(&words) == "stale_recipient", "{words}");
    let stats = chain.rig.controller.stats(THREAD);
    assert_eq!((stats.images, stats.images_given_back), (0, 1), "a picture that was offered and not handed over was given back to the yes");

    // The agent that has the Thread now looks, and is given the picture of the same screen, which the yes held as given until the word came.
    let frame = chain.preview_frame();
    let retried = chain.whole(json!({ "op": "preview", "frame": frame, "image": allowed() }));
    assert_eq!(retried["content"][1]["type"], "image", "{retried}");
    let stats = chain.rig.controller.stats(THREAD);
    assert_eq!((stats.images, stats.images_given_back), (1, 1));
}
