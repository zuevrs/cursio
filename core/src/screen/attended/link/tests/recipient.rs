//! The agent's adapter, the door and the controller one over the other, over a fake window and a synthetic picture, with nobody's screen and without the Mac's adapter
//! (its link to the controller is read in `mac.rs` and `screen.rs`): what an agent that asks for the picture of a frame is given, as far as the person's yes goes and no further, and what it is
//! told when it is not given one. The first look at a display is the display and no picture; a picture is a second ask, of the frame that look gave, within the bound
//! that the agent named.

use crate::screen::attended::fake::Fake;
use crate::screen::attended::rig::Rig;
use crate::screen::attended::{Authority, Door, MOST_IMAGES, Scope, Signal};
use crate::screen::attended_agent::mcp::{self, Host};
use crate::screen::attended_agent::{Attended, Origin};
use serde_json::{Value, json};
use std::sync::Arc;

const THREAD: &str = "thread-1";

/// What an agent that takes pictures says at its start.
fn takes_pictures() -> Value {
    json!({
        "protocolVersion": 1,
        "agentCapabilities": { "promptCapabilities": { "image": true }, "mcpCapabilities": { "http": true, "sse": false } },
        "_meta": { "steering": { "supported": true } },
    })
}

/// The bound that the agent names for a picture.
fn bound() -> Value {
    json!({ "max_side": 512, "max_bytes": 100_000 })
}

/// What a display is to one that looks at it: a name, and nothing on it that is pressed.
fn a_display() -> Value {
    json!({ "role": "display", "name": "Screen 1" })
}

/// A backend with a display and a tiny synthetic picture of it, which it says it hid what is protected in.
fn the_display() -> Fake {
    Fake::new("Fixture").with_tree(a_display()).with_picture(8).with_masked()
}

fn code(said: &Value) -> &str {
    said["evidence"]["code"].as_str().unwrap_or("none")
}

/// An agent at a Thread, its adapter, the door to the controller, and the controller over a fake window.
struct Recipient {
    attended: Attended,
    door: Arc<Door>,
    rig: Rig,
    host: Host,
    display: bool,
}

impl Recipient {
    /// The person lent a whole display, to be looked at and never worked on, for ten minutes.
    fn of_a_display(fake: Fake) -> Recipient {
        let rig = Rig::over(fake);
        rig.open(THREAD);
        let grant = rig.controller.grant(THREAD, "w1", Scope::Display, Authority::View, 600_000).expect("the person's yes is taken");
        // The host names no window for a lease of the display.
        Recipient::at(rig, Host { thread: THREAD.into(), lease: grant.lease, window: None, generation: grant.generation }, true)
    }

    /// The person lent a window, to be worked in.
    fn of_a_window(fake: Fake) -> Recipient {
        let rig = Rig::over(fake);
        let grant = rig.grant_for(THREAD, Authority::Do, 600_000);
        Recipient::at(rig, Host { thread: THREAD.into(), lease: grant.lease, window: Some(grant.window), generation: grant.generation }, false)
    }

    fn at(rig: Rig, host: Host, display: bool) -> Recipient {
        let door = Arc::new(Door::new(rig.controller.clone()));
        door.bind(THREAD, true);
        let attended = Attended::new();
        let asks = door.clone();
        attended.connect(move |request: &Value| asks.ask(request));
        let bound = attended.bind(THREAD, "codex", &takes_pictures(), Origin::Person);
        assert!(bound.is_ok(), "{bound:?}");
        Recipient { attended, door, rig, host, display }
    }

    /// What the agent says, as the tool takes it, from the Thread that `host` is, and what it is answered with, whole: the text and, after it, a picture where one was given.
    /// A display is asked for by saying so.
    fn whole_as(&self, host: &Host, mut arguments: Value) -> Value {
        if self.display {
            arguments["scope"] = json!("display");
        }
        mcp::call_with(&self.attended, host, &arguments)
    }

    /// The same, as the answer that is in the text of the result.
    fn says_as(&self, host: &Host, arguments: Value) -> Value {
        let result = self.whole_as(host, arguments);
        serde_json::from_str(result["content"][0]["text"].as_str().unwrap_or("null")).unwrap_or(Value::Null)
    }

    fn says(&self, arguments: Value) -> Value {
        self.says_as(&self.host, arguments)
    }

    /// A look, and the frame it gave.
    fn looks(&self) -> (Value, Value) {
        let looked = self.says(json!({ "op": "preview" }));
        assert_eq!(looked["ok"], true, "{looked}");
        let frame = looked["tree"]["frame"].clone();
        (looked, frame)
    }

    /// The agent asks for the picture of a frame whose tree it has, to the bound it names.
    fn pictures(&self, frame: &Value, bound: Value) -> Value {
        self.says(json!({ "op": "preview", "frame": frame, "image": bound }))
    }

    /// How many times the backend was asked for a picture.
    fn pictures_made(&self) -> usize {
        self.rig.fake.seen().iter().filter(|request| request.get("image").is_some()).count()
    }
}

#[test]
fn the_first_look_at_a_display_is_the_display_and_no_picture_and_the_picture_is_a_second_ask_within_the_bound() {
    let r = Recipient::of_a_display(the_display());
    let (looked, frame) = r.looks();
    let tree = &looked["tree"];
    assert_eq!((tree["scope"].as_str(), tree["generation"].as_str(), frame.as_str()), (Some("display"), Some(r.host.generation.as_str()), Some("f1")));
    assert_eq!(tree["root"], json!({ "id": "root", "role": "display", "name": "Screen 1" }), "the display, and nothing on it that is pressed");
    assert!(looked["evidence"].get("image").is_none(), "a look is not a picture, and does not say one was seen: {looked}");
    assert_eq!(r.rig.controller.stats(THREAD).images, 0);
    assert_eq!(r.pictures_made(), 0, "no picture was asked of the backend, and the one a careless backend left in the look was held back");

    let result = r.whole_as(&r.host, json!({ "op": "preview", "frame": frame, "image": bound() }));
    let got: Value = serde_json::from_str(result["content"][0]["text"].as_str().unwrap_or("null")).unwrap_or(Value::Null);
    assert_eq!(got["ok"], true, "{got}");
    let image = &got["evidence"]["image"];
    assert_eq!((image["mime"].as_str(), image["width"].as_u64(), image["height"].as_u64()), (Some("image/png"), Some(4), Some(3)));
    // Mended to the new fact: the data of the picture is the image part of the result that follows the text, and is no longer in the text of the answer.
    assert_eq!(result["content"][1], json!({ "type": "image", "data": "AAAAAAAA", "mimeType": "image/png" }), "{result}");
    assert!(image.get("data").is_none() && image.get("note").is_none(), "only what a picture is goes on, and its data goes as the image part: {image}");
    assert_eq!(got["evidence"]["bound"], json!({ "side": 512, "bytes": 100_000, "cut": false }));
    let asked = r.rig.fake.seen().into_iter().rev().find(|request| request.get("image").is_some()).expect("the backend was asked for the picture");
    assert_eq!(asked["image"], bound(), "the bound goes on to the backend, which cuts to it");
    assert_eq!((asked["scope"].as_str(), asked["frame"].as_str(), asked.get("window").is_none()), (Some("display"), Some("f1"), true), "{asked}");
    assert_eq!(r.rig.controller.stats(THREAD).images, 1);
}

#[test]
fn a_picture_of_a_display_that_the_backend_does_not_say_it_hid_is_not_given_and_the_agent_is_told_why() {
    let r = Recipient::of_a_display(Fake::new("Fixture").with_tree(a_display()).with_picture(8));
    let (_, frame) = r.looks();
    // As often as it is asked, and never one of the few: what is refused leaves the screen, the yes and the agent's allowance as they were.
    for _ in 0..4 {
        let got = r.pictures(&frame, bound());
        assert_eq!((got["ok"].clone(), code(&got)), (json!(false), "bad_image"), "{got}");
        assert!(got["reason"].as_str().is_some_and(|why| why.contains("hidden")), "{got}");
        assert!(got["evidence"].get("image").is_none(), "{got}");
    }
    assert_eq!(r.rig.controller.stats(THREAD).images, 0);
    assert_eq!(r.pictures_made(), 4);
}

#[test]
fn a_picture_that_is_held_back_for_its_weight_uses_nothing_of_the_screen_the_yes_or_the_agents_few() {
    let r = Recipient::of_a_display(the_display());
    let (_, frame) = r.looks();
    // The backend's picture weighs 6 bytes: a bound of 5 holds it back, as often as it is asked for, which is more often than a yes has pictures.
    for _ in 0..MOST_IMAGES + 2 {
        let got = r.pictures(&frame, json!({ "max_side": 512, "max_bytes": 5 }));
        assert_eq!((got["ok"].clone(), code(&got)), (json!(false), "bad_image"), "{got}");
        assert!(got["reason"].as_str().is_some_and(|why| why.contains("heavier than was asked")), "{got}");
    }
    assert_eq!(r.rig.controller.stats(THREAD).images, 0);
    let got = r.pictures(&frame, bound());
    assert_eq!(got["ok"], true, "the screen, the yes and the agent's few were not used up by what was held back: {got}");
    assert_eq!(r.rig.controller.stats(THREAD).images, 1);
}

#[test]
fn a_screen_is_pictured_once_and_a_yes_so_many_times_and_what_is_over_the_cap_never_reaches_the_backend() {
    let r = Recipient::of_a_display(the_display());
    let (_, frame) = r.looks();
    assert_eq!(r.pictures(&frame, bound())["ok"], true);
    let again = r.pictures(&frame, bound());
    assert_eq!((again["ok"].clone(), code(&again)), (json!(false), "budget"), "{again}");
    assert_eq!(r.pictures_made(), 1, "the second ask for the same screen never reached the backend");
    // Another screen is another picture, up to what one yes is for.
    for _ in 1..MOST_IMAGES {
        r.rig.fake.change();
        let (_, frame) = r.looks();
        let got = r.pictures(&frame, bound());
        assert_eq!(got["ok"], true, "{got}");
    }
    r.rig.fake.change();
    let (_, frame) = r.looks();
    let over = r.pictures(&frame, bound());
    assert_eq!((over["ok"].clone(), code(&over)), (json!(false), "budget"), "{over}");
    assert_eq!(r.pictures_made(), MOST_IMAGES as usize);
    assert_eq!(r.rig.controller.stats(THREAD).images, MOST_IMAGES);
}

#[test]
fn a_picture_is_of_the_screen_that_was_seen_and_of_nothing_once_the_yes_is_held_or_gone() {
    let r = Recipient::of_a_display(the_display());
    let (_, frame) = r.looks();
    // The screen changed since the tree the agent read: the picture would be of another screen, so none is given and none is counted.
    r.rig.fake.change();
    let changed = r.pictures(&frame, bound());
    assert_eq!((changed["ok"].clone(), code(&changed)), (json!(false), "stale"), "{changed}");
    assert!(changed["evidence"].get("image").is_none(), "{changed}");
    assert_eq!(r.rig.controller.stats(THREAD).images, 0);
    // The old frame is not the one that the lease holds any more: it is refused before the backend is asked.
    let made = r.pictures_made();
    let old = r.pictures(&frame, bound());
    assert_eq!(code(&old), "stale", "{old}");
    assert_eq!(r.pictures_made(), made);
    // The agent looks again, and is given the picture of that.
    let (_, frame) = r.looks();
    assert_eq!(r.pictures(&frame, bound())["ok"], true);
    assert_eq!(r.rig.controller.stats(THREAD).images, 1);

    // The person's hands are on the screen: nothing is asked of the backend, and nothing is given. Then the person stops it: the same.
    r.rig.fake.change();
    let (_, frame) = r.looks();
    let made = r.pictures_made();
    assert!(r.rig.controller.signal(Signal::ManualInput));
    let held = r.pictures(&frame, bound());
    assert_eq!((held["ok"].clone(), code(&held)), (json!(false), "paused"), "{held}");
    assert!(r.rig.controller.signal(Signal::Stop));
    let gone = r.pictures(&frame, bound());
    assert_eq!((gone["ok"].clone(), code(&gone)), (json!(false), "revoked"), "{gone}");
    assert!(gone["evidence"].get("image").is_none(), "{gone}");
    assert_eq!(r.pictures_made(), made, "the backend was asked for a picture while the yes was held or gone");
}

#[test]
fn a_screen_that_is_another_one_now_ends_the_yes_and_no_picture_of_the_old_one_is_asked_for() {
    let r = Recipient::of_a_display(the_display());
    let (_, frame) = r.looks();
    r.rig.fake.recreate();
    let again = r.says(json!({ "op": "preview" }));
    assert_eq!((again["ok"].clone(), code(&again)), (json!(false), "window_gone"), "{again}");
    let made = r.pictures_made();
    let old = r.pictures(&frame, bound());
    assert_eq!((old["ok"].clone(), code(&old)), (json!(false), "window_gone"), "{old}");
    assert!(old["evidence"].get("image").is_none(), "{old}");
    assert_eq!(r.pictures_made(), made);
    assert_eq!(r.rig.controller.stats(THREAD).images, 0);
}

#[test]
fn nothing_is_shown_pressed_or_typed_on_a_display_whatever_the_agent_says() {
    let r = Recipient::of_a_display(the_display());
    let (_, frame) = r.looks();
    let before = r.rig.fake.ops().len();
    let asks = [
        json!({ "op": "show", "frame": frame, "selector": { "id": "root" } }),
        json!({ "op": "act", "frame": frame, "selector": { "id": "root" }, "action": { "kind": "press" } }),
        json!({ "op": "act", "frame": frame, "selector": { "id": "root" }, "action": { "kind": "set_value", "value": "x" } }),
    ];
    for ask in asks {
        let said = r.says(ask.clone());
        assert_eq!((said["ok"].clone(), code(&said)), (json!(false), "view_only"), "{ask}: {said}");
    }
    assert_eq!(r.rig.fake.ops().len(), before, "the backend was asked something of a display it is only looked at: {:?}", r.rig.fake.ops());
    assert!(r.rig.fake.clicks().is_empty() && r.rig.fake.shown().is_empty() && r.rig.fake.typed().is_empty());
}

#[test]
fn a_look_that_gives_neither_a_tree_nor_a_picture_is_not_a_look_that_was_done() {
    let r = Recipient::of_a_display(Fake::new("Fixture").with_tree(Value::Null).with_picture(8).with_masked());
    let looked = r.says(json!({ "op": "preview" }));
    assert_eq!((looked["ok"].clone(), code(&looked)), (json!(false), "failed"), "{looked}");
    assert!(looked.get("tree").is_none(), "{looked}");
    assert!(looked["evidence"].get("image").is_none(), "a picture that was not asked for is not a look: {looked}");
    assert_eq!(r.rig.controller.stats(THREAD).images, 0);
}

#[test]
fn another_thread_is_given_neither_the_look_nor_the_picture_of_a_lease_that_is_not_its_own() {
    let r = Recipient::of_a_display(the_display());
    let (_, frame) = r.looks();
    // A second Thread of the same agent, open and bound, to which nothing was lent.
    r.rig.open("thread-2");
    r.door.bind("thread-2", true);
    let bound_to = r.attended.bind("thread-2", "codex", &takes_pictures(), Origin::Person);
    assert!(bound_to.is_ok(), "{bound_to:?}");
    let other = Host { thread: "thread-2".into(), ..r.host.clone() };
    let looked = r.says_as(&other, json!({ "op": "preview" }));
    assert_eq!((looked["ok"].clone(), code(&looked)), (json!(false), "wrong_thread"), "{looked}");
    assert!(looked.get("tree").is_none(), "{looked}");
    // It has no tree of that frame to ask for the picture of, and the controller would not give it one for a lease that is not its own either.
    let pictured = r.says_as(&other, json!({ "op": "preview", "frame": frame, "image": bound() }));
    assert_eq!((pictured["ok"].clone(), code(&pictured)), (json!(false), "look_first"), "{pictured}");
    assert_eq!(r.pictures_made(), 0);
    assert_eq!(r.rig.controller.stats("thread-2").images, 0);
}

#[test]
fn a_window_with_nothing_protected_in_it_is_pictured_within_the_bound_and_one_with_a_protected_field_is_not_asked_for() {
    let plain = json!({ "role": "window", "name": "Plain", "children": [{ "ref": "b1", "role": "button", "name": "Go" }] });
    let r = Recipient::of_a_window(Fake::new("Fixture").with_tree(plain).with_picture(8));
    let (_, frame) = r.looks();
    let got = r.pictures(&frame, json!({ "max_side": 64, "max_bytes": 1_000 }));
    assert_eq!(got["ok"], true, "{got}");
    assert_eq!((got["evidence"]["image"]["width"].as_u64(), got["evidence"]["bound"]["side"].as_u64()), (Some(4), Some(64)));
    let asked = r.rig.fake.seen().into_iter().rev().find(|request| request.get("image").is_some()).expect("the backend was asked for the picture");
    assert_eq!((asked["image"].clone(), asked["window"].as_str()), (json!({ "max_side": 64, "max_bytes": 1_000 }), Some("w1")), "{asked}");

    // A window that has a field that is protected is not pictured: the door has no mask to give, and the backend is not asked.
    let r = Recipient::of_a_window(Fake::new("Fixture").with_picture(8));
    let (_, frame) = r.looks();
    let held = r.pictures(&frame, bound());
    assert_eq!((held["ok"].clone(), code(&held)), (json!(false), "protected"), "{held}");
    assert_eq!(r.pictures_made(), 0);
}
