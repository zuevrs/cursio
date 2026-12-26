//! Pictures: asked for after the tree, cut to a size, given a few times for a frame, held to the same bounds on the way back, and not of what is protected.

use super::kit::{GENERATION, LEASE, Rig, THREAD, WINDOW, held, initialize, said, small_picture};
use super::super::images::{self, Bound, DEFAULT_BYTES, DEFAULT_SIDE, MOST_BYTES, MOST_PER_FRAME, MOST_SIDE};
use super::super::mcp::{self, Host};
use super::super::{Attended, Origin};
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
    let result = rig.whole(picture(&frame, json!({ "max_side": 512, "max_bytes": 100_000 })));
    let (said, failed) = said(&result);
    assert_eq!((said["ok"].clone(), failed), (json!(true), false), "{said}");
    let image = &said["evidence"]["image"];
    assert_eq!((image["mime"].as_str(), image["width"].as_u64(), image["height"].as_u64()), (Some("image/png"), Some(64), Some(48)));
    assert_eq!(image["bytes"], 8, "the weight is what the base64 says");
    // Mended to the new fact: the data of the picture is the image part of the result that follows the text, and is no longer in the text of the answer.
    assert!(image.get("data").is_none(), "{said}");
    assert_eq!(result["content"][1], json!({ "type": "image", "data": "iVBORw0KGgo=", "mimeType": "image/png" }));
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
    // Mended to the new fact: an ask that came to no picture is not one of the frame's few, so all of these are asked of one frame (each was of a frame that was
    // looked at just before, while an ask counted whatever came of it), and the frame is still pictured twice after them.
    let (frame, _) = rig.look();
    for (image, why) in cases {
        *held(&rig.desk.picture) = image;
        let said = rig.call(json!({ "op": "preview", "frame": frame, "image": { "max_side": 512, "max_bytes": 100 } }));
        assert_eq!((said["ok"].clone(), code(&said)), (json!(false), "bad_image"), "{why}: {said}");
        assert!(said["evidence"].get("image").is_none());
    }
    assert_eq!(rig.attended.counts().pictures, 0);
    *held(&rig.desk.picture) = small_picture();
    for _ in 0..MOST_PER_FRAME {
        assert_eq!(rig.call(picture(&frame, json!({ "max_side": 512, "max_bytes": 100_000 })))["ok"], true);
    }
    assert_eq!(code(&rig.call(picture(&frame, json!({})))), "enough_pictures");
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

#[test]
fn a_picture_that_was_refused_is_not_one_of_the_few_a_frame_is_given() {
    let rig = Rig::new();
    let (frame, _) = rig.look();
    rig.desk.hides.store(false, Ordering::SeqCst);
    for _ in 0..=MOST_PER_FRAME {
        assert_eq!(code(&rig.call(picture(&frame, json!({})))), "protected_in_view", "refused as often as it is asked");
    }
    rig.desk.hides.store(true, Ordering::SeqCst);
    for _ in 0..MOST_PER_FRAME {
        assert_eq!(rig.call(picture(&frame, json!({})))["ok"], true, "the frame was not used up by what was refused");
    }
    assert_eq!(code(&rig.call(picture(&frame, json!({})))), "enough_pictures");
    // The look, each ask that was refused, and each that was given: the one over the cap never reached the desk.
    assert_eq!(rig.desk.asked("preview").len(), 1 + (MOST_PER_FRAME as usize + 1) + MOST_PER_FRAME as usize);
}

#[test]
fn a_picture_of_the_display_is_asked_for_without_a_window_and_given_only_with_the_desks_word() {
    let mut rig = Rig::new();
    // The host names no window for a lease of the display, and nothing in a tree of it is protected, which says nothing of what is on it.
    rig.host.window = None;
    *held(&rig.desk.root) = json!({ "id": "d", "role": "display", "name": "Screen 1" });
    let looked = rig.call(json!({ "op": "preview", "scope": "display" }));
    assert_eq!(looked["ok"], true, "{looked}");
    assert_eq!(looked["tree"]["scope"], "display");
    assert!(looked["evidence"].get("image").is_none(), "a look at the display is not a picture of it: {looked}");
    let frame = looked["tree"]["frame"].as_str().unwrap_or("").to_string();
    let ask = || rig.call(json!({ "op": "preview", "scope": "display", "frame": frame, "image": { "max_side": 512, "max_bytes": 100_000 } }));

    rig.desk.hides.store(false, Ordering::SeqCst);
    let held_back = ask();
    assert_eq!((held_back["ok"].clone(), code(&held_back)), (json!(false), "protected_in_view"), "{held_back}");
    assert!(held_back["evidence"].get("image").is_none());
    assert_eq!(rig.attended.counts().pictures, 0);

    rig.desk.hides.store(true, Ordering::SeqCst);
    let given = ask();
    assert_eq!(given["ok"], true, "{given}");
    assert_eq!((given["evidence"]["image"]["width"].as_u64(), given["evidence"]["bound"]["side"].as_u64()), (Some(64), Some(512)));
    // What the desk was asked is the display's own: a scope and no window, and no mask, for no element of it is named.
    let asked = rig.desk.asked("preview");
    let last = asked.last().expect("the desk was asked for the picture");
    assert_eq!((last["scope"].as_str(), last.get("window").is_none(), last.get("mask").is_none()), (Some("display"), true, true), "{last}");
    assert_eq!(rig.attended.counts().pictures, 1);
}

#[test]
fn a_picture_that_a_core_leaves_in_an_answer_that_is_not_a_picture_is_not_passed_on() {
    let attended = Attended::new();
    // A careless core: a picture in every answer, asked for or not.
    attended.connect(|request: &Value| match request["op"].as_str() {
        Some("preview") => json!({
            "ok": true, "reason": "seen",
            "tree": { "window": WINDOW, "generation": GENERATION, "frame": "f1", "root": { "id": "w", "role": "window", "name": "Fixture" } },
            "evidence": { "image": small_picture(), "kept": "yes" },
        }),
        _ => json!({ "ok": true, "reason": "done", "evidence": { "image": small_picture() } }),
    });
    assert!(attended.bind(THREAD, "codex", &initialize(true), Origin::Person).is_ok());
    let host = Host { thread: THREAD.into(), lease: LEASE.into(), window: Some(WINDOW.into()), generation: GENERATION.into() };
    let looked = said(&mcp::call_with(&attended, &host, &json!({ "op": "preview" }))).0;
    assert_eq!(looked["ok"], true, "{looked}");
    assert!(looked["evidence"].get("image").is_none(), "{looked}");
    assert_eq!(looked["evidence"]["kept"], "yes", "the rest of the evidence goes on");
    let paused = said(&mcp::call_with(&attended, &host, &json!({ "op": "pause" }))).0;
    assert!(paused["evidence"].get("image").is_none(), "{paused}");
}

#[test]
fn what_the_core_said_of_a_picture_it_held_back_goes_on_with_the_refusal() {
    let bound = Bound { side: 512, bytes: 1_000 };
    let said = json!({ "ok": true, "reason": "seen", "evidence": { "image_dropped": "the picture is heavier than was asked" } });
    let refused = images::vet(&said, bound, false).expect_err("no picture came");
    assert_eq!(refused.code, "bad_image");
    assert!(refused.reason.contains("heavier than was asked"), "{}", refused.reason);
    let silent = images::vet(&json!({ "ok": true, "reason": "seen", "evidence": {} }), bound, false).expect_err("no picture came");
    assert!(silent.reason.ends_with("is not there"), "{}", silent.reason);
}

#[test]
fn refusal_discards_nested_pixels_and_receipts_even_with_disguised_keys() {
    let source = json!({
        "ok": false, "reason": "done",
        "evidence": {"code":"denied","image":small_picture(),
            "details":[{"im\u{200b}age":small_picture(),"receipt":"host-only"," x ":21}]}
    });
    let bound = Bound { side: DEFAULT_SIDE, bytes: DEFAULT_BYTES };
    assert!(images::vet(&source, bound, false).is_err());
    let reply = super::super::reply::from_core(&source);
    let (text, image) = images::parted(reply);
    assert!(image.is_none());
    assert_eq!(text["evidence"]["details"][0], json!({}));
    assert_eq!(text["evidence"]["code"], "denied");
    assert_eq!(text["evidence"]["next"], "stop");
    assert!(text["evidence"].get("image").is_none());
}
