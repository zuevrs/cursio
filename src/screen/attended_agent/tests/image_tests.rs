//! Pictures: asked for after the tree, cut to a size, given a few times for a frame, held to the same bounds on the way back, and not of what is protected.

use super::kit::{Rig, THREAD, held};
use super::super::Origin;
use super::super::images::{DEFAULT_BYTES, DEFAULT_SIDE, MOST_BYTES, MOST_PER_FRAME, MOST_SIDE};
use serde_json::{Value, json};
use std::sync::atomic::Ordering;

fn code(answer: &Value) -> &str {
    answer["evidence"]["code"].as_str().unwrap_or("")
}

fn picture(frame: &str, ask: Value) -> Value {
    json!({ "op": "preview", "frame": frame, "image": ask })
}

#[test]
fn a_picture_is_of_a_frame_that_was_looked_at_and_is_given_inside_its_bound() {
    let rig = Rig::new();
    let (frame, _) = rig.look();
    let said = rig.call(picture(&frame, json!({ "max_side": 512, "max_bytes": 100_000 })));
    assert_eq!(said["ok"], true, "{said}");
    let image = &said["evidence"]["image"];
    assert_eq!((image["mime"].as_str(), image["width"].as_u64(), image["height"].as_u64()), (Some("image/png"), Some(64), Some(48)));
    assert_eq!(image["bytes"], 8, "the weight is what the base64 says");
    assert_eq!(image["data"], "iVBORw0KGgo=");
    assert_eq!(said["evidence"]["bound"], json!({ "side": 512, "bytes": 100_000, "cut": false }));
    // The desk was asked for the bound, and was told what is protected so that it hides it.
    let asked = rig.desk.asked("preview");
    assert_eq!(asked.len(), 2);
    assert_eq!(asked[1]["image"], json!({ "max_side": 512, "max_bytes": 100_000 }));
    assert_eq!(asked[1]["mask"], json!(["f2", "f3", "f4", "f5"]));
    assert_eq!(rig.attended.counts().pictures, 1);
}

#[test]
fn what_the_agent_asks_for_is_cut_to_what_is_allowed() {
    let rig = Rig::new();
    let (frame, _) = rig.look();
    let said = rig.call(picture(&frame, json!({ "max_side": 100_000, "max_bytes": 900_000_000 })));
    assert_eq!(said["ok"], true, "{said}");
    assert_eq!(said["evidence"]["bound"], json!({ "side": MOST_SIDE, "bytes": MOST_BYTES, "cut": true }));
    let said = rig.call(picture(&frame, json!({})));
    assert_eq!(said["evidence"]["bound"], json!({ "side": DEFAULT_SIDE, "bytes": DEFAULT_BYTES, "cut": false }), "an agent that says nothing gets the smaller bound");
    const { assert!(MOST_SIDE >= DEFAULT_SIDE && MOST_BYTES >= DEFAULT_BYTES, "the default is within the most") };

    // Nought is not a size: it is one, and a picture of the desk's that is larger than that is not passed on.
    let (frame, _) = rig.look();
    let said = rig.call(picture(&frame, json!({ "max_side": 0, "max_bytes": 0 })));
    assert_eq!(code(&said), "bad_image", "{said}");
    let asked = rig.desk.asked("preview");
    assert_eq!(asked.last().map(|request| request["image"].clone()), Some(json!({ "max_side": 1, "max_bytes": 1 })));
}

#[test]
fn a_frame_is_pictured_only_so_many_times_and_only_when_it_was_looked_at() {
    let rig = Rig::new();
    assert_eq!(code(&rig.call(picture("frame-1", json!({})))), "look_first", "no tree of it was given");
    let (frame, _) = rig.look();
    for _ in 0..MOST_PER_FRAME {
        assert_eq!(rig.call(picture(&frame, json!({})))["ok"], true);
    }
    let said = rig.call(picture(&frame, json!({})));
    assert_eq!((said["ok"].clone(), code(&said)), (json!(false), "enough_pictures"));
    assert_eq!(rig.desk.asked("preview").len(), 1 + MOST_PER_FRAME as usize, "the extra ask never reached the core");
    let (again, _) = rig.look();
    assert_eq!(rig.call(picture(&again, json!({})))["ok"], true, "a new look is a new frame");
}

#[test]
fn an_agent_that_takes_no_pictures_is_told_what_it_lacks_and_the_desk_is_not_asked() {
    let rig = Rig::of(Origin::Person, false);
    let (frame, _) = rig.look();
    let said = rig.call(picture(&frame, json!({})));
    assert_eq!((said["ok"].clone(), code(&said)), (json!(false), "no_images"));
    assert_eq!(said["evidence"]["missing"], json!(["images"]));
    assert_eq!(rig.desk.asked("preview").len(), 1, "only the look reached the desk");
    let counts = rig.attended.counts();
    assert_eq!(counts.missing.get("images"), Some(&2), "once when the Thread was bound and once for the ask");
    assert_eq!(counts.pictures, 0);
}

#[test]
fn a_picture_that_the_desk_gives_wrongly_is_not_passed_on() {
    let rig = Rig::new();
    let big = "A".repeat(4 * 100);
    let cases = [
        (json!({ "mime": "image/svg+xml", "width": 8, "height": 8, "data": "iVBORw0KGgo=" }), "a kind that is no picture that goes on"),
        (json!({ "mime": "image/png", "width": 4_000, "height": 8, "data": "iVBORw0KGgo=" }), "wider than the side allowed"),
        (json!({ "mime": "image/png", "width": 8, "height": 0, "data": "iVBORw0KGgo=" }), "no height"),
        (json!({ "mime": "image/png", "width": 8, "height": 8, "data": "not base64!" }), "not base64"),
        (json!({ "mime": "image/png", "width": 8, "height": 8, "data": "iVBO=Rw0" }), "padding in the middle"),
        (json!({ "mime": "image/png", "width": 8, "height": 8, "data": "iVBORw0KGgo" }), "not a whole number of groups"),
        (json!({ "mime": "image/png", "width": 8, "height": 8, "data": "" }), "nothing in it"),
        (json!({ "mime": "image/png", "width": 8, "height": 8, "data": big }), "heavier than the bytes asked for"),
        (json!({ "mime": "image/png", "width": 8, "height": 8 }), "no data"),
        (json!("a picture"), "no object"),
    ];
    for (image, why) in cases {
        *held(&rig.desk.picture) = image;
        // An ask counts as a picture of its frame whatever comes of it, so each is made of a frame that was looked at just before.
        let (frame, _) = rig.look();
        let said = rig.call(json!({ "op": "preview", "frame": frame, "image": { "max_side": 512, "max_bytes": 100 } }));
        assert_eq!((said["ok"].clone(), code(&said)), (json!(false), "bad_image"), "{why}: {said}");
        assert!(said["evidence"].get("image").is_none());
    }
    assert_eq!(rig.attended.counts().pictures, 0);
}

#[test]
fn a_frame_with_a_protected_element_is_pictured_only_when_the_desk_says_it_hid_it() {
    let rig = Rig::new();
    let (frame, _) = rig.look();
    rig.desk.hides.store(false, Ordering::SeqCst);
    let said = rig.call(picture(&frame, json!({})));
    assert_eq!((said["ok"].clone(), code(&said)), (json!(false), "protected_in_view"), "{said}");
    assert!(said["evidence"].get("image").is_none());
    rig.desk.hides.store(true, Ordering::SeqCst);
    assert_eq!(rig.call(picture(&frame, json!({})))["ok"], true);
}

#[test]
fn a_frame_with_nothing_protected_is_pictured_with_no_mask() {
    let rig = Rig::new();
    *held(&rig.desk.root) = json!({ "id": "r", "role": "window", "name": "Plain", "children": [ { "id": "b", "role": "button", "name": "Go" } ] });
    rig.desk.hides.store(false, Ordering::SeqCst);
    let (frame, _) = rig.look();
    let said = rig.call(picture(&frame, json!({})));
    assert_eq!(said["ok"], true, "{said}");
    assert!(rig.desk.asked("preview")[1].get("mask").is_none());
    assert_eq!(rig.attended.frames_of(THREAD), 1);
}

#[test]
fn a_frame_of_another_build_is_not_pictured() {
    let mut rig = Rig::new();
    let (frame, _) = rig.look();
    rig.new_build("gen-2", "window-2");
    assert_eq!(code(&rig.call(picture(&frame, json!({})))), "stale");
    assert_eq!(rig.desk.asked("preview").len(), 1);
}
