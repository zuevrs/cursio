//! The picture that an answer handed to the agent, read back from the answer once it was written, and shown on the screen of the Thread only while the Thread holds the yes that the answer was
//! given under: what the person sees is what the agent was given, and never a newer picture or one of a yes that is over.

use super::*;
use crate::screen::attended::Rect;
use crate::screen::attended_host::station::tests::{OTHER, Scene, scene};
use crate::screen::attended_host::tests::THREAD;
use crate::screen::attended_ui as ui;
use crate::unpoisoned::Locked as _;
use serde_json::json;

/// How programs came to run: none was started by another, which no test here asks.
struct Nobody;

impl Kin for Nobody {
    fn parent(&self, _: u32) -> Option<u32> {
        None
    }
}

/// The session says no pane has a program: no call is made here, and none needs a sender.
fn nowhere(_: u32) -> Option<u32> {
    None
}

/// A PNG of `width` by `height` points, as small as the encoder makes one.
fn png(width: u32, height: u32) -> Vec<u8> {
    crate::term_images::encode_uncompressed_png(width, height, 2, &vec![7; (width * height * 3) as usize]).expect("a picture")
}

/// The result of a call as the agent's adapter makes it: the answer as text, with the picture as the image part beside it.
fn result(ok: bool, frame: &str, picture: &[u8], kind: &str) -> Value {
    let answer = json!({ "ok": ok, "reason": "", "tree": { "frame": frame }, "evidence": { "image": { "mime": kind, "width": 4, "height": 3, "bytes": picture.len() } } });
    json!({ "content": [{ "type": "text", "text": answer.to_string() }, { "type": "image", "data": crate::mcp::base64(picture), "mimeType": kind }], "isError": !ok })
}

fn carrying(frame: &str) -> Value {
    result(true, frame, &png(4, 3), "image/png")
}

#[test]
fn the_picture_of_a_result_is_read_back_with_the_frame_of_its_tree() {
    let picture = png(4, 3);
    let read = seen::frame_of(&result(true, "f7", &picture, "image/png")).expect("a picture that goes with a frame");
    assert_eq!((read.id.as_str(), read.width, read.height, read.at), ("f7", 4, 3, None), "the size is the one that the picture's own head says, and where the window stood is not in an answer");
    assert_eq!(*read.png, picture, "the bytes are the ones that were handed over");
}

#[test]
fn a_result_that_is_not_ok_or_has_no_picture_or_frame_shows_nothing() {
    let picture = png(4, 3);
    assert!(seen::frame_of(&result(false, "f1", &picture, "image/png")).is_none(), "a refusal gave nothing");

    let answer = |tree: Value| json!({ "ok": true, "reason": "", "tree": tree }).to_string();
    let text_only = json!({ "content": [{ "type": "text", "text": answer(json!({ "frame": "f1" })) }] });
    assert!(seen::frame_of(&text_only).is_none(), "a tree with no picture");
    let image = json!({ "type": "image", "data": crate::mcp::base64(&picture), "mimeType": "image/png" });
    for (what, tree) in [("no frame", json!({})), ("an empty frame", json!({ "frame": "" })), ("a frame that is not a word", json!({ "frame": 7 }))] {
        let said = json!({ "content": [{ "type": "text", "text": answer(tree) }, image.clone()] });
        assert!(seen::frame_of(&said).is_none(), "{what}");
    }
    for (what, said) in [("a result of no parts", json!({})), ("parts that are not a list", json!({ "content": "x" })), ("an answer that is not JSON", json!({ "content": [{ "type": "text", "text": "x" }, image.clone()] }))] {
        assert!(seen::frame_of(&said).is_none(), "{what}");
    }
}

#[test]
fn a_picture_that_is_not_a_png_that_is_what_it_says_is_not_shown() {
    let picture = png(4, 3);
    assert!(seen::frame_of(&result(true, "f1", &picture, "image/jpeg")).is_none(), "only a PNG is drawn");
    assert!(seen::frame_of(&result(true, "f1", b"not a picture at all, and long enough to have a head", "image/png")).is_none(), "bytes that are no picture's");
    assert!(seen::frame_of(&result(true, "f1", b"\x89PNG\r\n\x1a\n", "image/png")).is_none(), "a signature and no size");
    let mut said = result(true, "f1", &picture, "image/png");
    said["content"][1]["data"] = json!("not base64 !!");
    assert!(seen::frame_of(&said).is_none(), "data that is not base64");
    said["content"][1]["data"] = json!("A".repeat(8 << 20));
    assert!(seen::frame_of(&said).is_none(), "a picture heavier than the adapter hands over");
}

/// The relay over a scene in which the person said Go for the Thread and it is the one in front.
fn lent() -> (Scene, Arc<Relay>) {
    let scene = scene();
    scene.thread(THREAD);
    scene.thread(OTHER);
    scene.station.select(Some(THREAD));
    scene.go(THREAD);
    let relay = Relay::new(scene.station.clone(), Arc::new(Nobody), Arc::new(Panes::new(scene.station.clone(), Arc::new(nowhere))));
    (scene, relay)
}

/// An answer to the Thread's call that carries `envelope`, given under the yes `grant`.
fn answered(thread: &str, grant: Option<String>, envelope: Value) -> Answered {
    Answered { text: envelope.to_string(), call: Some((thread.to_string(), json!({ "op": "preview" }))), envelope, carried: Vec::new(), grant, pictures: Vec::new() }
}

fn shown_id(scene: &Scene) -> Option<String> {
    scene.station.voice().and_then(|shown| shown.frame).map(|frame| frame.id)
}

#[test]
fn a_picture_that_was_written_to_the_agent_is_shown_with_where_the_window_stood_when_it_was_handed_over() {
    let (scene, relay) = lent();
    assert_eq!(scene.station.voice().map(|shown| (shown.phase, shown.frame)), Some((ui::Phase::Live, None)), "nothing was seen yet");
    *scene.machine.place.locked() = Some(Rect { x: 100.0, y: 100.0, w: 400.0, h: 200.0 });
    let grant = grant_of(THREAD);
    assert!(grant.is_some(), "the Thread holds the yes");

    relay.delivered(&answered(THREAD, grant, carrying("f1")));
    let frame = scene.station.voice().and_then(|shown| shown.frame).expect("the picture is shown");
    assert_eq!((frame.id.as_str(), frame.width, frame.height), ("f1", 4, 3));
    assert_eq!(frame.at, Some(ui::Rect::new(100.0, 100.0, 400.0, 200.0)), "where the platform said the window stood");
}

#[test]
fn a_picture_whose_window_place_is_not_known_is_shown_with_none() {
    let (scene, relay) = lent();
    relay.delivered(&answered(THREAD, grant_of(THREAD), carrying("f1")));
    assert_eq!(scene.station.voice().and_then(|shown| shown.frame).map(|frame| frame.at), Some(None), "nothing is drawn over a picture that the platform cannot place");
}

#[test]
fn a_picture_is_shown_only_under_the_yes_that_the_call_was_answered_under() {
    let (scene, relay) = lent();
    let grant = grant_of(THREAD);
    // The yes changed while the call was made: the answer is of no yes that goes on.
    relay.delivered(&answered(THREAD, None, carrying("f1")));
    relay.delivered(&answered(THREAD, Some("another-lease".to_string()), carrying("f2")));
    assert_eq!(shown_id(&scene), None, "an answer of a yes that is not the Thread's now shows nothing");
    // A call that was no call of the agent's has no Thread and no yes.
    let mut nobody = answered(THREAD, grant.clone(), carrying("f3"));
    nobody.call = None;
    relay.delivered(&nobody);
    assert_eq!(shown_id(&scene), None);
    // An answer of a Thread that holds no share is not drawn on the share of another.
    relay.delivered(&answered(OTHER, grant.clone(), carrying("f4")));
    assert_eq!(shown_id(&scene), None);

    relay.delivered(&answered(THREAD, grant, carrying("f5")));
    assert_eq!(shown_id(&scene), Some("f5".to_string()));
}

#[test]
fn a_new_look_replaces_the_picture_and_a_stop_takes_it_away() {
    let (scene, relay) = lent();
    relay.delivered(&answered(THREAD, grant_of(THREAD), carrying("f1")));
    relay.delivered(&answered(THREAD, grant_of(THREAD), carrying("f2")));
    assert_eq!(shown_id(&scene), Some("f2".to_string()), "what the agent saw last");

    scene.press(ui::Intent::Stop);
    let over = scene.station.voice().expect("the end is still told");
    assert_eq!((over.phase, over.frame), (ui::Phase::Over(ui::EndWhy::Person), None), "nothing of the share that is over is kept");
}

#[test]
fn the_voice_of_the_station_is_the_thread_in_front_and_none_where_none_is_open() {
    let scene = scene();
    scene.thread(THREAD);
    assert!(scene.station.voice().is_none(), "no Thread is in front");
    scene.station.select(Some(THREAD));
    assert!(scene.station.voice().is_none(), "the Thread holds no share");
    scene.go(THREAD);
    assert!(scene.station.voice().is_some_and(|shown| shown.phase == ui::Phase::Live));
    scene.station.select(Some(OTHER));
    assert!(scene.station.voice().is_none(), "another Thread is in front, and it holds none");
}
