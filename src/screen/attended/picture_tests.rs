//! The picture of a screen as the controller gives it, over a fake window and no real screen: the bound that an agent named is read and goes on to the backend, and a picture of more is held back and not
//! counted; a whole display is pictured only with the backend's word that it hid what is protected, and is asked for without a window (the host names none for a lease of the display); a picture that
//! is refused is not a look of the minute.

use super::budget::{Asked, shape};
use super::fake::Fake;
use super::rig::Rig;
use super::{Authority, Code, Grant, ImageBound, MOST_LOOKS_PER_MINUTE, Request, Scope};
use serde_json::{Value, json};

const THREAD: &str = "thread-1";

fn code(reply: &Value) -> &str {
    reply["code"].as_str().unwrap_or("none")
}

fn over(fake: Fake) -> (Rig, Grant) {
    let rig = Rig::over(fake);
    let grant = rig.grant_for(THREAD, Authority::Do, 600_000);
    (rig, grant)
}

/// A look at the window that asks for the picture of `frame`, with `image` as what is said of it.
fn picture_of(rig: &Rig, grant: &Grant, frame: &Value, image: Value) -> Value {
    rig.ask(
        &Rig::agent(THREAD),
        json!({ "v": 1, "op": "preview", "lease": grant.lease, "window": grant.window, "generation": grant.generation, "frame": frame, "image": image }),
    )
}

#[test]
fn an_image_that_is_a_bound_is_read_and_written_back_and_one_that_is_not_a_size_is_refused() {
    let held = json!({ "v": 1, "op": "preview", "lease": "l", "window": "w", "generation": "g", "frame": "f" });
    let with = |image: Value| {
        let mut request = held.clone();
        request["image"] = image;
        request
    };
    let bounded = with(json!({ "max_side": 512, "max_bytes": 100_000 }));
    let read = Request::parse(&bounded).expect("a bound is a request");
    assert_eq!((read.image, read.image_bound), (true, Some(ImageBound { side: 512, bytes: 100_000 })));
    assert_eq!(read.to_value(), bounded, "the bound goes on to the backend as it came");
    let plain = Request::parse(&with(json!(true))).expect("a picture with no bound is a request");
    assert_eq!((plain.image, plain.image_bound), (true, None));
    assert_eq!(plain.to_value()["image"], true);
    let none = Request::parse(&with(json!(false))).expect("no picture is a request");
    assert_eq!((none.image, none.image_bound), (false, None));
    assert!(none.to_value().get("image").is_none());

    let cases = [
        ("no keys", json!({})),
        ("a side of nothing", json!({ "max_side": 0, "max_bytes": 5 })),
        ("a weight of nothing", json!({ "max_side": 5, "max_bytes": 0 })),
        ("only a side", json!({ "max_side": 5 })),
        ("a side that is a fraction", json!({ "max_side": 5.5, "max_bytes": 5 })),
        ("a side that is not a number of pixels", json!({ "max_side": 5_000_000_000_u64, "max_bytes": 5 })),
        ("a key that is not one", json!({ "max_side": 5, "max_bytes": 5, "path": "x" })),
        ("a word", json!("yes")),
    ];
    for (what, image) in cases {
        let refusal = Request::parse(&with(image)).expect_err(what);
        assert_eq!(refusal.code, Code::BadRequest, "{what}: {}", refusal.reason);
    }
}

#[test]
fn a_picture_of_the_display_is_asked_for_without_a_window_and_a_picture_of_a_window_is_not() {
    let display = json!({ "v": 1, "op": "preview", "scope": "display", "lease": "l", "generation": "g", "frame": "f", "image": true });
    let asked = Request::parse(&display).expect("the host names no window for a lease of the display");
    assert_eq!((asked.scope, asked.window), (Scope::Display, None));
    let window = json!({ "v": 1, "op": "preview", "lease": "l", "generation": "g", "frame": "f", "image": true });
    assert_eq!(Request::parse(&window).expect_err("a window is named").code, Code::BadRequest);
    // What is not held is still not a request: a lease and a frame are asked for whatever the scope.
    for key in ["lease", "generation", "frame"] {
        let mut request = display.clone();
        request.as_object_mut().expect("an object").remove(key);
        assert_eq!(Request::parse(&request).expect_err(key).code, Code::BadRequest, "{key}");
    }
}

#[test]
fn a_picture_of_more_than_the_agent_said_it_can_take_is_held_back_and_not_counted() {
    let (rig, grant) = over(Fake::new("Fixture").with_picture(100));
    let frame = rig.look(THREAD, &grant)["frame"].clone();
    // The backend's picture is 4 by 3 and weighs 75 bytes.
    for (side, bytes, said) in [(3, 1_000, "larger than was asked"), (4, 74, "heavier than was asked")] {
        let got = picture_of(&rig, &grant, &frame, json!({ "max_side": side, "max_bytes": bytes }));
        assert_eq!(got["ok"], true, "the look itself is given: {got}");
        assert!(got["evidence"].get("image").is_none(), "{got}");
        assert!(got["evidence"]["image_dropped"].as_str().is_some_and(|why| why.contains(said)), "{got}");
        assert_eq!(rig.controller.stats(THREAD).images, 0);
    }
    // What the backend is asked is the bound, so that it can cut to it.
    let asked = rig.fake.seen().into_iter().rev().find(|request| request.get("image").is_some()).expect("the backend was asked for a picture");
    assert_eq!(asked["image"], json!({ "max_side": 4, "max_bytes": 74 }));
    // Within the bound the picture is given, and it is the first of this frame: what was held back was not used.
    let got = picture_of(&rig, &grant, &frame, json!({ "max_side": 4, "max_bytes": 75 }));
    assert_eq!(got["evidence"]["image"]["width"], 4, "{got}");
    assert_eq!(rig.controller.stats(THREAD).images, 1);
}

#[test]
fn a_picture_of_a_whole_display_goes_on_only_with_the_backends_word_that_it_hid_what_is_protected() {
    let picture = json!({ "mime": "image/png", "width": 4, "height": 3, "data": "AAAA" });
    let display = Some(Asked { bound: None, hidden: true });
    for (masked, given) in [(json!(true), true), (json!(false), false), (json!("yes"), false), (Value::Null, false)] {
        let shaped = shape(None, Some(json!({ "image": picture, "masked": masked })), display);
        assert_eq!(shaped.picture, given, "{masked}");
        let evidence = shaped.evidence.expect("the evidence is kept");
        assert_eq!(evidence.get("image").is_some(), given, "{masked}: {evidence}");
        assert_eq!(evidence.get("image_dropped").is_some(), !given, "{masked}: {evidence}");
    }
    let silent = shape(None, Some(json!({ "image": picture })), display);
    assert!(!silent.picture, "no word is no word");
    // A window is held to the list of its protected elements by the agent's adapter, and the word is not asked of it here.
    let window = shape(None, Some(json!({ "image": picture })), Some(Asked { bound: None, hidden: false }));
    assert!(window.picture);
    // And what was not asked for is not given, whatever the word.
    let unasked = shape(None, Some(json!({ "image": picture, "masked": true })), None);
    assert!(!unasked.picture);
}

#[test]
fn a_whole_display_is_pictured_by_the_frame_it_was_looked_at_in_and_is_looked_at_and_nothing_else() {
    for (fake, given) in [(Fake::new("Fixture").with_picture(8).with_masked(), true), (Fake::new("Fixture").with_picture(8), false)] {
        let rig = Rig::over(fake);
        rig.open(THREAD);
        let grant = rig.controller.grant(THREAD, "w1", Scope::Display, Authority::View, 60_000).expect("the person's yes is taken");
        // The host names no window for a lease of the display.
        let held = json!({ "v": 1, "scope": "display", "lease": grant.lease, "generation": grant.generation });
        let ask = |more: Value| {
            let mut request = held.clone();
            for (key, value) in more.as_object().into_iter().flatten() {
                request[key.as_str()] = value.clone();
            }
            rig.ask(&Rig::agent(THREAD), request)
        };
        let looked = ask(json!({ "op": "preview" }));
        assert_eq!(looked["ok"], true, "{looked}");
        assert!(looked["evidence"].get("image").is_none(), "{looked}");
        let frame = looked["frame"].clone();
        let got = ask(json!({ "op": "preview", "frame": frame, "image": { "max_side": 512, "max_bytes": 1_000 } }));
        assert_eq!(got["ok"], true, "the look itself is given: {got}");
        assert_eq!(got["evidence"].get("image").is_some(), given, "{got}");
        assert_eq!(rig.controller.stats(THREAD).images, if given { 1 } else { 0 });
        // Nothing is shown, pressed or typed on it, and what says so is the lease's word and not that a window was left out.
        let show = ask(json!({ "op": "show", "frame": frame, "selector": { "name": "Save" } }));
        assert_eq!(code(&show), "view_only", "{show}");
        let act = ask(json!({ "op": "act", "frame": frame, "selector": { "name": "Save" }, "action": { "kind": "click" } }));
        assert_eq!(code(&act), "view_only", "{act}");
        assert!(rig.fake.clicks().is_empty());
    }
}

#[test]
fn asks_for_a_picture_that_the_backend_holds_back_are_looks_of_the_minute_and_so_are_capped() {
    let (rig, grant) = over(Fake::new("Fixture").with_picture(100));
    let frame = rig.look(THREAD, &grant)["frame"].clone();
    // A bound of 1 holds back the 4 by 3 picture, as often as it is asked for: each ask reaches the backend, and each is a look of the minute.
    for _ in 1..MOST_LOOKS_PER_MINUTE {
        let got = picture_of(&rig, &grant, &frame, json!({ "max_side": 1, "max_bytes": 1 }));
        assert_eq!(got["ok"], true, "{got}");
        assert!(got["evidence"].get("image").is_none(), "{got}");
    }
    let capped = picture_of(&rig, &grant, &frame, json!({ "max_side": 1, "max_bytes": 1 }));
    assert_eq!(code(&capped), "budget", "{capped}");
    assert_eq!(rig.controller.stats(THREAD).images, 0);
    // The minute goes by, and nothing was used of what was held back: the screen is pictured.
    rig.wait(60_000);
    assert_eq!(picture_of(&rig, &grant, &frame, json!(true))["ok"], true);
    assert_eq!(rig.controller.stats(THREAD).images, 1);
}

#[test]
fn a_picture_that_is_refused_is_not_a_look_of_the_minute() {
    let (rig, grant) = over(Fake::new("Fixture").with_picture(10));
    let first = rig.look(THREAD, &grant);
    assert_eq!(picture_of(&rig, &grant, &first["frame"], json!(true))["ok"], true);
    // A screen is pictured once: more asks than looks are allowed in a minute are each refused for it, and each is refused before it is a look.
    for _ in 0..=MOST_LOOKS_PER_MINUTE {
        let again = picture_of(&rig, &grant, &first["frame"], json!(true));
        assert_eq!(code(&again), "budget", "{again}");
    }
    assert_eq!(rig.look(THREAD, &grant)["ok"], true, "the looks of the minute were not spent by pictures that were refused");
}
